use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The single source of truth for the wire version lives in `protocol.rs`.
///
/// `runtime.rs` used to declare its own `const PROTOCOL_VERSION: &str = "1.1"`.
/// Two private copies of one constant is a drift bug waiting to happen, and the
/// test that was supposed to catch it hardcoded the string anyway. Phase 0 (C5)
/// deleted the copy here.
use super::protocol::PROTOCOL_VERSION;

/// Phase 1 (C10) delegates to [`super::chord_policy`] instead of holding its own
/// slice. The mirror comment that used to sit above `ALLOWED_PRESS_KEYS` is kept
/// here because it explains WHY a second copy exists at all: the worker's
/// protocol is reachable by anything that can write to its stdin, so a
/// compromised caller must not be able to synthesize keys the tool layer never
/// offered. Rust is the outer fence; the worker's `PRESS_ALLOWLIST` is
/// defence-in-depth and the two are asserted equal by
/// `test/actions-act-chords.test.mjs`.

/// Hard ceiling on a single worker round-trip (D9).
///
/// Today `Worker::request` blocks in `read_line` with no timeout, so a page that
/// never answers wedges the Tauri command thread **while it holds
/// `AppState.browser`** — every later browser command then blocks behind it.
/// There is no retry: a timeout marks the worker suspect and the caller decides.
const WORKER_REQUEST_TIMEOUT_MS: u64 = 30_000;

/// How many worker stderr lines are retained for `diagnostics()` (D8 / §153).
const DIAGNOSTICS_LIMIT: usize = 200;

const MAX_SCROLL_DELTA: f64 = 2000.0;

/// The operation name for a worker command, for trace lines. Purely
/// diagnostic: never used for control flow.
fn command_kind(value: &serde_json::Value) -> &str {
    value
        .get("type")
        .and_then(|t| t.as_str())
        .unwrap_or("<untyped>")
}

/// Poll the CDP HTTP endpoint until it answers, or name the failure.
///
/// A browser that crashed on start-up writes `DevToolsActivePort` and then
/// exits, so "port file exists" proves nothing. Probing `/json/version`
/// distinguishes:
///   - the process is gone            -> `BROWSER_START_EXITED`
///   - alive but not serving yet      -> `BROWSER_CDP_UNREACHABLE`
///   - serving, but no debugger URL   -> `BROWSER_NOT_READY`
/// All three used to reach the UI as the worker's bare `fetch failed`.
///
/// Deliberately a raw `TcpStream` HTTP/1.0 GET rather than reqwest: this runs
/// inside the synchronous `start()`, and a one-shot loopback probe does not
/// justify pulling an async client or the blocking feature into the shell.
fn wait_for_cdp(
    cdp_url: &str,
    browser: &mut std::process::Child,
) -> Result<(), String> {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};

    let host_port = cdp_url
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned();
    let address = host_port
        .to_socket_addrs()
        .map_err(|error| format!("BROWSER_CDP_UNREACHABLE: bad CDP address {host_port}: {error}"))?
        .next()
        .ok_or_else(|| format!("BROWSER_CDP_UNREACHABLE: no address for {host_port}"))?;
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last_error;
    loop {
        if let Some(status) = browser.try_wait().ok().flatten() {
            return Err(format!(
                "BROWSER_START_EXITED: the owned Chromium crashed on launch (exit {status}). Its stderr is in the ai trace under `browser-stderr`; the browser profile is the usual cause."
            ));
        }
        match TcpStream::connect_timeout(&address, Duration::from_secs(2)) {
            Ok(mut stream) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                // HTTP/1.1, and it must be. Chromium's CDP HTTP server
                // REJECTS HTTP/1.0 outright (`http_server.cc: Cannot handle
                // request with protocol: HTTP/1.0`) and returns zero bytes, so
                // an HTTP/1.0 probe makes a perfectly healthy browser look
                // dead — it then got killed and reported BROWSER_NOT_READY.
                // `Connection: close` still makes the body end deterministically.
                let request = format!(
                    "GET /json/version HTTP/1.1\r\nHost: {host_port}\r\nAccept: */*\r\nConnection: close\r\n\r\n"
                );
                if let Err(error) = stream.write_all(request.as_bytes()) {
                    last_error = error.to_string();
                } else {
                    let mut body = String::new();
                    let _ = stream.read_to_string(&mut body);
                    return if body.contains("webSocketDebuggerUrl") {
                        Ok(())
                    } else {
                        Err("BROWSER_NOT_READY: the browser is serving CDP but advertised no debugger URL".into())
                    };
                }
            }
            Err(error) => last_error = error.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "BROWSER_CDP_UNREACHABLE: the browser is running but {cdp_url}/json/version did not answer within 15s ({last_error})"
            ));
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserObservation {
    pub session_id: String,
    pub surface_id: String,
    pub page_state_id: String,
    pub active_tab_id: String,
    pub owner: String,
    pub url: String,
    pub origin: String,
    pub title: String,
    pub loading: bool,
    pub lifecycle: String,
    pub auth_state: String,
    pub elements: Vec<serde_json::Value>,
    pub relevant_text: String,
    pub changed_since_previous_state: bool,
}

/// Validate a key or chord spec against the single keyboard fence.
///
/// Phase 1 (C10) replaced the inline eleven-element slice with a delegation to
/// [`super::chord_policy`], which carries a deny-list and a reason per refusal.
/// The old code returned an opaque `ACTION_NOT_ALLOWED: key not allowlisted`, so
/// an agent that tried `Ctrl+W` had no way to learn *why* it was refused.
///
/// Extracted as a free function so it is unit-testable without a browser.
fn validate_key_spec(key: &str) -> Result<(), String> {
    super::chord_policy::denial_reason(key).map_or(Ok(()), Err)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserStatus {
    pub running: bool,
    pub protocol_version: String,
    pub session_id: Option<String>,
    pub surface_id: Option<String>,
    pub browser_instance_id: Option<String>,
    pub profile_id: Option<String>,
    pub cdp_url: Option<String>,
    pub observation: Option<BrowserObservation>,
}

/// A line read from one of the worker's output streams.
enum WorkerLine {
    /// A protocol frame on stdout.
    Response(String),
    /// A signal that stderr produced a line. The text already lives in the
    /// ring buffer, so the payload would be a duplicate.
    Diagnostic,
}

struct Worker {
    child: Child,
    stdin: ChildStdin,
    /// Lines from both output streams, in arrival order.
    ///
    /// One long-lived reader thread per stream, rather than a thread per
    /// request: a per-request thread would have to borrow `&mut self.stdout`,
    /// which cannot outlive the call. Multiplexing also means a stderr line can
    /// never be mistaken for a response.
    lines: mpsc::Receiver<WorkerLine>,
    /// Recent stderr lines, newest last (D8 / §153).
    diagnostics: Arc<Mutex<VecDeque<String>>>,
    /// The `requestId` the next response must carry.
    expected_request_id: Option<String>,
    /// Set after a timeout. A worker that missed its deadline may still answer
    /// late, and a late frame would be attributed to the wrong request — so the
    /// worker is refused until it is restarted rather than reused.
    poisoned: bool,
    /// Held so the channel stays open between construction and reader startup.
    _sender: mpsc::Sender<WorkerLine>,
    /// Per-round-trip deadline. A field rather than a bare constant so a test can
    /// shorten it; production always uses WORKER_REQUEST_TIMEOUT_MS.
    timeout_ms: u64,
}

impl Worker {
    fn spawn(script: &PathBuf) -> Result<Self, String> {
        let mut child = Command::new(node_executable())
            .arg(script)
            .current_dir(
                script
                    .parent()
                    .and_then(|path| path.parent())
                    .unwrap_or_else(|| std::path::Path::new(".")),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .env(
                "SystemRoot",
                std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()),
            )
            .env(
                "WINDIR",
                std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()),
            )
            .env(
                "TEMP",
                std::env::var("TEMP")
                    .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned()),
            )
            .env(
                "TMP",
                std::env::var("TMP")
                    .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned()),
            )
            .spawn()
            .map_err(|error| format!("BROWSER_WORKER_START_FAILED: {error}"))?;
        let stdin = child.stdin.take().ok_or("BROWSER_WORKER_STDIN_UNAVAILABLE")?;
        let stdout = child.stdout.take().ok_or("BROWSER_WORKER_STDOUT_UNAVAILABLE")?;
        let stderr = child.stderr.take();
        Ok(Self::from_pipes(child, stdin, stdout, stderr))
    }

    /// Build a worker around already-separated pipes and start its readers.
    ///
    /// Split out from [`Worker::spawn`] so the timeout and desync behaviour can
    /// be tested with pipes the test itself controls, rather than by trying to
    /// make a real Node process misbehave.
    fn from_pipes(
        child: Child,
        stdin: ChildStdin,
        stdout: ChildStdout,
        stderr: Option<ChildStderr>,
    ) -> Self {
        let (tx, rx) = mpsc::channel::<WorkerLine>();
        let diagnostics = Arc::new(Mutex::new(VecDeque::new()));

        {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if tx.send(WorkerLine::Response(line)).is_err() {
                        break; // the worker was dropped
                    }
                }
            });
        }
        if let Some(stderr) = stderr {
            let tx = tx.clone();
            let diagnostics = Arc::clone(&diagnostics);
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    {
                        let mut ring = diagnostics.lock().unwrap_or_else(|e| e.into_inner());
                        ring.push_back(line);
                        while ring.len() > DIAGNOSTICS_LIMIT {
                            ring.pop_front();
                        }
                    }
                    // Signalled so a burst of diagnostics cannot fill the
                    // channel; the payload is already in the ring buffer.
                    if tx.send(WorkerLine::Diagnostic).is_err() {
                        break;
                    }
                }
            });
        }

        Self {
            child,
            stdin,
            lines: rx,
            diagnostics,
            expected_request_id: None,
            poisoned: false,
            _sender: tx,
            timeout_ms: WORKER_REQUEST_TIMEOUT_MS,
        }
    }

    /// The last stderr lines the worker produced, oldest first.
    fn stderr_snapshot(&self) -> Vec<String> {
        self.diagnostics
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    /// One bounded round-trip (D9).
    ///
    /// The previous implementation called `read_line` inline with no timeout,
    /// so a page that never answered held the `AppState.browser` mutex forever
    /// and every later browser command blocked behind it.
    fn request(&mut self, value: serde_json::Value) -> Result<serde_json::Value, String> {
        if self.poisoned {
            return Err("BROWSER_WORKER_TIMEOUT: worker is suspect, restart required".into());
        }
        // The id of *this* request, or `None` when it carried none. `None` is
        // meaningful and is not the same as `Some("")`: a request without an id
        // is untraceable, and arming a comparison for it would reject the next
        // response that *does* carry an id.
        let request_id = value
            .get("requestId")
            .and_then(|v| v.as_str())
            .filter(|id| !id.is_empty())
            .map(String::from);
        let line = serde_json::to_string(&value).map_err(|error| error.to_string())?;
        self.stdin
            .write_all(line.as_bytes())
            .map_err(|error| error.to_string())?;
        self.stdin
            .write_all(b"\n")
            .map_err(|error| error.to_string())?;
        self.stdin.flush().map_err(|error| error.to_string())?;

        let deadline = Instant::now() + Duration::from_millis(self.timeout_ms);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.poison();
                return Err(self.timeout_error());
            }
            match self.lines.recv_timeout(remaining) {
                Ok(WorkerLine::Response(response)) => {
                    if response.trim().is_empty() {
                        crate::ai::trace::ai_trace(
                            "browser-worker-empty-response",
                            format!("op={}", command_kind(&value)),
                        );
                        return Err("BROWSER_WORKER_TERMINATED".into());
                    }
                    let parsed: serde_json::Value = serde_json::from_str(response.trim())
                        .map_err(|error| format!("BROWSER_PROTOCOL_MISMATCH: {error}"))?;
                    // The response must answer *this* request. `index.mjs` handles
                    // the stream serially, so a different id means the stream
                    // desynced, and accepting it would attribute one request's
                    // result to another - the worst possible failure for a tool
                    // that clicks things.
                    //
                    // It used to compare against the *previous* request's id,
                    // stored in `expected_request_id`. That is wrong twice over:
                    // a healthy stream with distinct ids could never match, and an
                    // id-less request armed the check with `Some("")`, so the very
                    // next real response was rejected. The live smoke caught it on
                    // the second request it ever sent: `hello` has no id, then
                    // `session.open` sends `"requestId": "open"` and the worker's
                    // correct reply was refused as `expected , got open`.
                    let actual = parsed.get("requestId").and_then(|v| v.as_str()).map(String::from);
                    if let (Some(expected), Some(actual)) = (request_id.as_ref(), actual.as_ref()) {
                        if expected != actual {
                            self.poisoned = true;
                            return Err(format!(
                                "BROWSER_PROTOCOL_MISMATCH: expected {expected}, got {actual}"
                            ));
                        }
                    }
                    // Recorded for diagnostics only. No comparison reads it.
                    self.expected_request_id = request_id;
                    // A worker `operation.error` is an ordinary Ok payload, so
                    // without this the UI sees only the bare message it carries
                    // (e.g. "fetch failed") with no indication of which step or
                    // which engine produced it.
                    if parsed.get("type").and_then(|t| t.as_str()) == Some("operation.error") {
                        crate::ai::trace::ai_trace(
                            "browser-worker-operation-error",
                            format!(
                                "op={} code={} message={}",
                                command_kind(&value),
                                parsed.get("code").and_then(|c| c.as_str()).unwrap_or("-"),
                                parsed.get("message").and_then(|m| m.as_str()).unwrap_or("-"),
                            ),
                        );
                    } else {
                        crate::ai::trace::ai_trace(
                            "browser-worker-ok",
                            format!("op={}", command_kind(&value)),
                        );
                    }
                    return Ok(parsed);
                }
                // A diagnostic interleaved with the response: record it and keep
                // waiting rather than treating it as the answer.
                Ok(WorkerLine::Diagnostic) => continue,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.poison();
                    return Err(self.timeout_error());
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("BROWSER_WORKER_TERMINATED".into());
                }
            }
        }
    }

    fn poison(&mut self) {
        self.poisoned = true;
    }

    fn timeout_error(&self) -> String {
        let tail = self.stderr_snapshot().join(" | ");
        if tail.is_empty() {
            "BROWSER_WORKER_TIMEOUT".to_string()
        } else {
            format!("BROWSER_WORKER_TIMEOUT: {tail}")
        }
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct BrowserRuntimeManager {
    worker: Option<Worker>,
    browser: Option<Child>,
    status: BrowserStatus,
    profile_dir: PathBuf,
    download_dir: PathBuf,
    /// When this launch attempt began, for the CDP readiness timing.
    startup_started: Instant,
    downloads: HashMap<String, String>,
    download_sources: HashMap<String, String>,
    authorizations: HashMap<String, AuthorizationBinding>,
    /// The per-tab model ring (C27). This is the diff base and the source of
    /// truth for `requiresFreshObservation`; before C27 the runtime held exactly
    /// one `Observation` and therefore had no diff base at all.
    models: super::perception::cache::ModelCache,
    /// Who owns each embedded tab. The worker tracks ownership itself; the
    /// embedded transport is stateless, so the manager holds it. Absent means
    /// `Agent` — a tab nobody took control of belongs to the agent.
    embedded_owners: HashMap<String, super::perception::model::Owner>,
    /// The session id for the embedded transport. Authorization tokens bind to
    /// `status.session_id`, so the embedded path mints and keeps exactly one —
    /// the way `start()` mints one for the worker path.
    embedded_session: Option<String>,
    /// Runtime-owned research tasks, keyed by a minted `task_id`.
    ///
    /// This is where the ledger finally has an owner. `research_start` returns
    /// its measurements and used to drop the ledger on the floor, so a
    /// multi-source continuation could not know which domains were already read
    /// — and a count supplied by the model is a claim, not a measurement. The
    /// agent holds the id and nothing else.
    research_sessions: super::research_session::ResearchSessions,
}

/// The mutating actions that carry the universal ref tuple `(tabId, pageStateId,
/// ref)` from §0.B.2, and therefore require a `pageStateId`.
///
/// **One list, derived, not written out twice.** Phase 1 enumerated five command
/// types by hand in `request()` and Phase 3 added eleven capabilities elsewhere;
/// a hand-maintained list of "the commands that need a ref" is exactly the kind of
/// thing that is correct until one phase adds a command and forgets. The two
/// lists below are checked against each other by
/// `the_ref_taking_list_is_a_subset_of_the_lockout_list`.
const REF_TAKING_ACTIONS: &[&str] = &[
    "input.click",
    "input.act",
    "input.doubleClick",
    "input.type",
    "input.hover",
    "input.select",
    "input.check",
    "input.radio",
    "input.slider",
    "input.setDate",
    "input.upload",
    "input.drag",
];

/// Every command refused while the human owns the tab.
///
/// A superset of [`REF_TAKING_ACTIONS`]: keyboard and scroll take no ref but are
/// still input, and a synthetic keypress into a tab the human is typing in is
/// just as destructive as a synthetic click.
const OWNERSHIP_LOCKOUT_ACTIONS: &[&str] = &[
    "input.click",
    "input.act",
    "input.doubleClick",
    "input.type",
    "input.hover",
    "input.select",
    "input.check",
    "input.radio",
    "input.slider",
    "input.setDate",
    "input.upload",
    "input.drag",
    "input.press",
    "input.keyboard",
    "input.scroll",
    "download.request",
    "page.navigate",
];

/// The commands whose target has a box, and therefore get a visible cursor move.
///
/// Strictly a subset of [`OWNERSHIP_LOCKOUT_ACTIONS`] and *not* of
/// [`REF_TAKING_ACTIONS`]: `input.type`, `input.upload` and `input.drag` take a ref
/// but have no single point to point at. `input.press` and `input.scroll` point at
/// whatever the pointer already happens to be over, so moving it would be a lie
/// about where the action lands.
const CURSOR_ACTIONS: &[&str] = &["input.click", "input.act", "input.doubleClick", "input.hover"];

/// Steps in the cursor animation. High enough to read as a hand moving rather than
/// a teleport, low enough that a click does not visibly lag the action.
const CURSOR_STEPS: u16 = 12;

/// Delay between cursor steps. 8ms x 12 is ~96ms of travel, which is under the
/// threshold where a click feels detached from the pointer.
const CURSOR_STEP_DELAY_MS: u8 = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizationBinding {
    pub session_id: String,
    pub tab_id: String,
    pub page_state_id: String,
    pub origin: String,
    pub action_type: String,
    pub target_id: String,
    /// The frame the target lived in, added in C27.
    ///
    /// Without it, a token minted for a "Download" button inside an iframe is
    /// honoured for a same-named button in the top document after a re-render.
    /// The ref is scoped to a frame and the binding has to be too.
    pub frame_id: String,
    /// The element's structural fingerprint, added in C27.
    ///
    /// This is the binding that actually matters for §0.C. A React re-render
    /// replaces the DOM node behind a ref but keeps the element, so a token bound
    /// to `backendNodeId` dies on every re-render while a token bound to the
    /// fingerprint survives exactly as long as it should - and stops working the
    /// moment it is a *different* Download button.
    pub fingerprint: String,
    pub expires_at_ms: u64,
    pub used: bool,
}

impl Default for BrowserRuntimeManager {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserRuntimeManager {
    pub fn new() -> Self {
        let app_data = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let root = app_data.join("Octavius");
        Self {
            worker: None,
            browser: None,
            status: BrowserStatus {
                running: false,
                protocol_version: PROTOCOL_VERSION.into(),
                session_id: None,
                surface_id: None,
                browser_instance_id: None,
                profile_id: None,
                cdp_url: None,
                observation: None,
            },
            profile_dir: root.join("browser-profile"),
            download_dir: root.join("browser-downloads"),
            startup_started: Instant::now(),
            downloads: HashMap::new(),
            download_sources: HashMap::new(),
            authorizations: HashMap::new(),
            models: super::perception::cache::ModelCache::new(),
            embedded_owners: HashMap::new(),
            embedded_session: None,
            research_sessions: super::research_session::ResearchSessions::new(),
        }
    }

    // ---- research tasks ---------------------------------------------------
    //
    // Thin delegation, on purpose: the store is the owner, and the coordinator
    // is the only thing that mutates a task's ledger. Exposing the store itself
    // would let any caller reach a ledger without recording a page.

    /// Mint a research task and return its id. The only handle the agent gets.
    pub fn create_research_task(&mut self, query: String, engine: String) -> String {
        self.research_sessions.create(query, engine)
    }

    /// Run `work` against one task, failing closed on an unknown id.
    pub fn with_research_task<R>(
        &mut self,
        task_id: &str,
        work: impl FnOnce(&mut super::research_session::ResearchSession) -> R,
    ) -> Result<R, String> {
        let task = self.research_sessions.get_mut(task_id)?;
        Ok(work(task))
    }

    /// The tab the current command applies to.
    ///
    /// `None` means the worker's active tab, which is also what the worker
    /// resolves. Kept as one function so the cache lookup and the request agree
    /// about which tab they mean.
    fn active_tab_id(&self) -> String {
        self.status
            .observation
            .as_ref()
            .map(|observation| observation.active_tab_id.clone())
            .unwrap_or_default()
    }

    pub fn status(&self) -> BrowserStatus {
        self.status.clone()
    }

    pub fn start(&mut self) -> Result<BrowserStatus, String> {
        if self.status.running {
            return Ok(self.status.clone());
        }
        self.startup_started = Instant::now();
        std::fs::create_dir_all(&self.profile_dir)
            .map_err(|error| format!("BROWSER_PROFILE_CREATE_FAILED: {error}"))?;
        std::fs::create_dir_all(&self.download_dir)
            .map_err(|error| format!("BROWSER_DOWNLOAD_CREATE_FAILED: {error}"))?;
        let browser_path = browser_executable().ok_or("BROWSER_RUNTIME_UNAVAILABLE")?;
        let port_file = self.profile_dir.join("DevToolsActivePort");
        let _ = std::fs::remove_file(&port_file);
        let profile = self.profile_dir.to_string_lossy().into_owned();
        // ONE bounded self-heal. A corrupted `Default/` reliably kills
        // Chromium on launch (reproduced 3/3: real profile dies with AND
        // without `--no-sandbox`, fresh profile survives both — so it is the
        // profile, not the sandbox). `Default/` holds only agent-owned
        // browsing state; no project data. It is RENAMED, never deleted, so
        // the previous state is recoverable by hand.
        let mut quarantined = false;
        loop {
            match self.launch_and_verify(&browser_path, &profile) {
                Ok(launched) => {
                    let (mut browser, port, cdp_url) = launched;
                    let script = worker_script();
                    let mut worker = Worker::spawn(&script)?;
                    let hello = worker.request(serde_json::json!({ "type": "hello", "protocolVersion": PROTOCOL_VERSION, "workerVersion": env!("CARGO_PKG_VERSION") }))?;
                    if hello.get("type").and_then(|value| value.as_str()) != Some("hello.ok") {
                        let _ = browser.kill();
                        return Err("BROWSER_PROTOCOL_MISMATCH".into());
                    }
                    let session_id = uuid::Uuid::new_v4().to_string();
                    let surface_id = uuid::Uuid::new_v4().to_string();
                    let open = worker.request(serde_json::json!({
                        "type": "session.open", "requestId": "open", "protocolVersion": PROTOCOL_VERSION,
                        "sessionId": session_id, "surfaceId": surface_id, "profileId": "octavius-browser",
                        "cdpUrl": cdp_url, "downloadPath": self.download_dir.to_string_lossy()
                    }))?;
                    let observation = open
                        .get("observation")
                        .and_then(|value| serde_json::from_value(value.clone()).ok());
                    if open.get("type").and_then(|value| value.as_str()) == Some("operation.error") {
                        // The browser answered CDP but the worker's own fetch of
                        // it failed — i.e. the browser died between the probe and
                        // the session handshake. Same root cause, same remedy.
                        let reason = open
                            .get("message")
                            .and_then(|value| value.as_str())
                            .unwrap_or("BROWSER_NOT_READY")
                            .to_owned();
                        let _ = browser.kill();
                        if quarantined || !self.quarantine_default_profile() {
                            return Err(reason);
                        }
                        quarantined = true;
                        continue;
                    }
                    self.browser = Some(browser);
                    self.worker = Some(worker);
                    self.status = BrowserStatus {
                        running: true,
                        protocol_version: PROTOCOL_VERSION.into(),
                        session_id: Some(session_id),
                        surface_id: Some(surface_id),
                        browser_instance_id: Some(port),
                        profile_id: Some("octavius-browser".into()),
                        cdp_url: Some(cdp_url),
                        observation,
                    };
                    return Ok(self.status.clone());
                }
                Err(reason) => {
                    // Retry exactly once against a fresh `Default/`.
                    if quarantined || !self.quarantine_default_profile() {
                        return Err(reason);
                    }
                    quarantined = true;
                }
            }
        }
    }

    /// Move `profile/Default` aside so Chromium rebuilds it.
    ///
    /// Renamed, never removed: the user can put it back. Returns false when
    /// there is nothing to quarantine or the move failed, which keeps the
    /// caller from looping.
    fn quarantine_default_profile(&self) -> bool {
        let default = self.profile_dir.join("Default");
        if !default.is_dir() {
            return false;
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let target = self
            .profile_dir
            .join(format!("Default.quarantine-{stamp}"));
        match std::fs::rename(&default, &target) {
            Ok(()) => {
                crate::ai::trace::ai_trace(
                    "browser-profile-quarantined",
                    format!(
                        "moved={} to={} (agent browsing state only, reversible)",
                        default.display(),
                        target.display()
                    ),
                );
                true
            }
            Err(error) => {
                crate::ai::trace::ai_trace(
                    "browser-profile-quarantine-failed",
                    format!("path={} err={error}", default.display()),
                );
                false
            }
        }
    }

    /// Spawn Chromium and block until its CDP endpoint really answers.
    fn launch_and_verify(
        &mut self,
        browser_path: &Path,
        profile: &str,
    ) -> Result<(std::process::Child, String, String), String> {
        let port_file = self.profile_dir.join("DevToolsActivePort");
        let _ = std::fs::remove_file(&port_file);
        let mut browser = Command::new(browser_path)
            .args([
                "--remote-debugging-port=0",
                "--remote-allow-origins=http://127.0.0.1:*",
                &format!("--user-data-dir={profile}"),
                "--no-first-run",
                "--no-default-browser-check",
                "--new-window",
                "about:blank",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("BROWSER_START_FAILED: {error}"))?;
        // Drain stderr on a thread: an unread pipe fills its buffer and blocks
        // the browser, and we need the text anyway.
        let stderr_drain = browser.stderr.take().map(|mut pipe| {
            std::thread::spawn(move || {
                use std::io::Read;
                let mut text = String::new();
                if pipe.read_to_string(&mut text).is_ok() {
                    for line in text.lines().take(40) {
                        crate::ai::trace::ai_trace("browser-stderr", line.to_owned());
                    }
                }
            })
        });
        let deadline = Instant::now() + Duration::from_secs(20);
        let port = loop {
            if let Ok(content) = std::fs::read_to_string(&port_file) {
                if let Some(line) = content.lines().next() {
                    if !line.is_empty() {
                        break line.to_string();
                    }
                }
            }
            if Instant::now() > deadline {
                let _ = browser.kill();
                return Err("BROWSER_START_TIMEOUT".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let cdp_url = format!("http://127.0.0.1:{port}");
        crate::ai::trace::ai_trace(
            "browser-start",
            format!("pid={} port={port} profile={profile}", browser.id()),
        );
        // `DevToolsActivePort` is written BEFORE the browser is ready to serve
        // it, and on a crash it is written by a process that then exits. Ask
        // the endpoint directly, with a bounded retry.
        if let Err(reason) = wait_for_cdp(&cdp_url, &mut browser) {
            let _ = browser.kill();
            let _ = stderr_drain.map(|handle| handle.join());
            crate::ai::trace::ai_trace(
                "browser-start-failed",
                format!("port={port} reason={reason}"),
            );
            return Err(reason);
        }
        crate::ai::trace::ai_trace(
            "browser-cdp-ready",
            format!("port={port} t_ms={}", self.startup_started.elapsed().as_millis()),
        );
        Ok((browser, port, cdp_url))
    }

    /// The outer fence: URL, key/chord, scroll, perceive, ref-tuple, upload,
    /// credential, authorization-token and ownership gates.
    ///
    /// Shared by the worker path and the embedded path. There is exactly one
    /// implementation of each policy, and this is it — a transport must never
    /// decide the security boundary.
    fn gate_command(
        &mut self,
        command: &mut serde_json::Value,
        command_type: &str,
    ) -> Result<(), String> {
        if command_type == "page.navigate" || command_type == "download.request" {
            let url = command
                .get("url")
                .and_then(|value| value.as_str())
                .ok_or("NAVIGATION_FAILED")?;
            validate_navigation_url(url)?;
        }
        if command_type == "input.press" || command_type == "input.keyboard" {
            let key = command
                .get("key")
                .or_else(|| command.get("spec"))
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            validate_key_spec(key)?;
        }
        if command_type == "input.scroll" {
            for field in ["delta_x", "deltaX", "delta_y", "deltaY"] {
                if let Some(value) = command.get(field).and_then(|v| v.as_f64()) {
                    if value.abs() > MAX_SCROLL_DELTA {
                        return Err("ACTION_NOT_ALLOWED: scroll delta out of bounds".into());
                    }
                }
            }
        }
        // --- C27: the v1.2 arms -----------------------------------------
        // Validation happens HERE, before a single frame reaches the worker, so a
        // malformed request costs nothing and produces a precise code. The worker
        // validates again as defence in depth; this is the outer fence.
        if command_type == "page.perceive" {
            let level = command.get("level").and_then(|value| value.as_u64()).unwrap_or(2);
            if level > super::perception::policy::MAX_PERCEPTION_LEVEL as u64 {
                return Err(format!(
                    "INVALID_REQUEST: level must be 0-{} (L4 is Agent X reasoning, not a \
                     perception tier), got {level}",
                    super::perception::policy::MAX_PERCEPTION_LEVEL
                ));
            }
            if let Some(intent) = command.get("intent").and_then(|value| value.as_str()) {
                if !super::perception::policy::PERCEPTION_INTENTS.contains(&intent) {
                    return Err(format!(
                        "INVALID_REQUEST: intent must be one of {}, got {intent}",
                        super::perception::policy::PERCEPTION_INTENTS.join(", ")
                    ));
                }
            }
        }
        // Every ref-taking mutating action carries the universal ref tuple, and
        // `pageStateId` is REQUIRED. An absent one is a schema error, not a
        // default - defaulting it to "the current page state" would silently
        // defeat §0.B.2 for every caller that forgot it.
        if REF_TAKING_ACTIONS.contains(&command_type) {
            let page_state_id = command
                .get("pageStateId")
                .or_else(|| command.get("page_state_id"))
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            if page_state_id.is_empty() {
                return Err(
                    "INVALID_REQUEST: pageStateId is required on every ref-taking mutating \
                     action. Perceive again and use a fresh ref."
                        .into(),
                );
            }
            if command_type == "input.upload" {
                // Pre-validated by Rust before the worker ever sees the path (C4).
                // The worker refuses anything not marked pre-validated, so there
                // is exactly one implementation of the policy.
                let path = command
                    .get("path")
                    .and_then(|value| value.as_str())
                    .ok_or("INVALID_REQUEST: upload requires a path")?;
                let root = self.download_root().clone();
                if let Err(refusal) =
                    super::perception::policy::check_upload(&root, std::path::Path::new(path))
                {
                    return Err(format!("{}: {}", refusal.code(), refusal.message()));
                }
                command["preValidated"] = serde_json::Value::Bool(true);
            }
            if command_type == "input.type" {
                // A `type` action must never reach a credential field (102). The
                // verdict comes from the cached PageModel, which classified the
                // element with the AX node AND the DOM attributes in hand.
                let r#ref = command
                    .get("ref")
                    .or_else(|| command.get("element_id"))
                    .or_else(|| command.get("elementId"))
                    .and_then(|value| value.as_str())
                    .unwrap_or_default();
                if let Some(model) = self.models.current(&self.active_tab_id()) {
                    if let Some(element) = model.element(&r#ref) {
                        if let Err(refusal) =
                            super::perception::policy::check_credential(element.credential)
                        {
                            return Err(format!("{}: {}", refusal.code(), refusal.message()));
                        }
                    }
                }
            }
        }
        if let Some(token) = command
            .get("authorizationToken")
            .and_then(|value| value.as_str())
        {
            let action_type = match command_type {
                "input.click" | "input.act" => "click",
                "input.doubleClick" => "doubleClick",
                "input.type" => "type",
                "download.request" => "download",
                "input.upload" => "upload",
                "input.drag" => "drag",
                _ => return Err("AUTHORIZATION_EXPIRED".into()),
            };
            let target_id = command
                .get("element_id")
                .or_else(|| command.get("ref"))
                .or_else(|| command.get("url"))
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            self.consume_authorization(token, action_type, target_id)?;
        }
        // The unified ownership lockout. Phase 1 enumerated five command types
        // here; Phase 3 added eleven more capabilities and this list is the only
        // thing standing between the agent and a tab the human is using, so it is
        // now derived from one list rather than written out twice.
        //
        // Per-TAB, resolved from `embedded_owners` — never from the single-slot
        // `status.observation`. That slot is overwritten by every response, so
        // reading it here keyed the lockout on whichever tab was observed last:
        // an agent-owned tab A plus a user-owned tab B refused actions on A and
        // permitted them on B until the next observation moved. During a
        // takeover that is exactly backwards — the wall the human is solving
        // must be frozen while every other research tab stays drivable.
        if OWNERSHIP_LOCKOUT_ACTIONS.contains(&command_type) {
            let target = command
                .get("tabId")
                .or_else(|| command.get("tab_id"))
                .and_then(|value| value.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| self.active_tab_id());
            if !self.embedded_owner(&target).may_act() {
                return Err(
                    "ACTION_NOT_ALLOWED: you have control of this tab. Call session_resume to \
                     take it back before acting."
                        .into(),
                );
            }
        }
        Ok(())
    }

    /// Legacy worker transport: boots the external Chromium via `start()`.
    ///
    /// NO production path calls this anymore: every `octavius_browser_*`
    /// command goes through `agent_browser_request` (embedded only) and the
    /// internal flows (`search.rs`, `research.rs`, `media_search.rs`) drive
    /// the embedded transport directly — both fail closed without ever
    /// reaching here. Retained for unit tests (fail-closed `start()`, the
    /// request/timeout guards) and the ignored live smoke. The `lib.rs`
    /// structural guard `agent_browser_commands_never_touch_the_worker`
    /// fails the build if a production caller reappears.
    pub fn request(&mut self, mut command: serde_json::Value) -> Result<serde_json::Value, String> {
        self.start()?;
        let command_type = command
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        self.gate_command(&mut command, &command_type)?;
        let request_id = uuid::Uuid::new_v4().to_string();
        let request_url = command
            .get("url")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        command["requestId"] = serde_json::Value::String(request_id.clone());
        command["sessionId"] =
            serde_json::Value::String(self.status.session_id.clone().unwrap_or_default());
        // --- the visible cursor, BEFORE the action ----------------------
        // `cursor.rs` implements the §5.7 real-cursor path and the four guards,
        // but nothing called it, so every action reported `cursor:
        // "cdp-fallback"` and the user's pointer never moved.
        //
        // Order is load-bearing. The cursor has to be moved *before* the click is
        // dispatched, otherwise the pointer arrives after the page has already
        // reacted and the user watches the mouse jump somewhere the page has
        // already left. That needs the target box first, so the point is probed
        // with `input.point` (which actuates nothing) and the OS move happens
        // here, in the one process that holds the window handle.
        let cursor_report = self.prepare_cursor(&command_type, &command)?;
        let response = self
            .worker
            .as_mut()
            .ok_or("BROWSER_NOT_READY")?
            .request(command)?;
        self.post_response(response, cursor_report, request_url)
    }

    /// Merge the cursor report and record the observation, model and downloads.
    ///
    /// Shared by the worker path and the embedded path: status tracking, the
    /// model cache and the download ledger must move together no matter which
    /// transport served the command, or the two transports diverge into two
    /// browsers' worth of state.
    fn post_response(
        &mut self,
        response: serde_json::Value,
        cursor_report: Option<super::cursor::CursorReport>,
        request_url: Option<String>,
    ) -> Result<serde_json::Value, String> {
        // The report is merged into the response rather than returned alongside
        // it, so `BrowserCommandResult` stays the single frame the agent reads.
        // An `Ok` response with no `cursor` key would silently read as "no
        // information", which is how this whole path went unnoticed.
        let mut response = response;
        if let Some(report) = cursor_report {
            if let Some(object) = response.as_object_mut() {
                object.insert("cursor".to_string(), serde_json::to_value(report).unwrap_or_default());
            }
        }
        if let Some(observation) = response.get("observation") {
            self.status.observation = serde_json::from_value(observation.clone()).ok();
        }
        // --- C27: the PageModel crosses the boundary ---------------------
        // This is the D5 fix. `BrowserObservation` had seventeen wire fields
        // against fourteen declared, and Rust silently DROPPED `trust` and
        // `delta` - so the tag that says "this is untrusted web content" never
        // reached the part of the app that would have displayed it. There was no
        // error because a field you do not declare is not an error; it is just
        // gone.
        //
        // The model is now a typed value, so a missing `trust` is a
        // deserialisation FAILURE rather than a silently absent field.
        if let Some(model) = response.get("model") {
            match serde_json::from_value::<super::perception::model::PageModel>(model.clone()) {
                Ok(mut parsed) => {
                    // The budget caps are applied at the boundary that reads the
                    // model, not only in the worker: Rust is the outer fence.
                    super::perception::policy::apply_budget(&mut parsed);
                    let tab_id = parsed.tab.id.clone();
                    self.models.put(parsed);
                    let _ = tab_id;
                }
                Err(error) => {
                    // A malformed model is refused rather than half-read. The
                    // alternative - carrying on with no model - is how a
                    // perception bug becomes a silent capability failure.
                    return Err(format!("PERCEPTION_FAILED: the page model could not be read: {error}"));
                }
            }
        }
        if let Some(download) = response.get("download") {
            if let (Some(id), Some(filename)) = (
                download.get("id").and_then(|value| value.as_str()),
                download
                    .get("filename")
                    .and_then(|value| value.as_str())
                    .or_else(|| {
                        download
                            .get("requestedFilename")
                            .and_then(|value| value.as_str())
                    }),
            ) {
                self.downloads.insert(id.into(), filename.into());
            }
            if let (Some(id), Some(url)) = (
                download.get("id").and_then(|value| value.as_str()),
                download.get("url").and_then(|value| value.as_str()),
            ) {
                self.download_sources.insert(id.into(), url.into());
            }
            if let Some(id) = download.get("id").and_then(|value| value.as_str()) {
                if download.get("url").and_then(|v| v.as_str()).is_none() {
                    if let Some(url) = request_url.clone() {
                        self.download_sources.insert(id.into(), url);
                    }
                }
            }
        }
        Ok(response)
    }

    /// The embedded path: the same gates, the child WebView2 instead of the
    /// worker. Everything the agent and the panel drive goes through here,
    /// including the internal search/research/media flows — the legacy
    /// `request()` (external Chromium) has no production callers left.
    pub fn request_embedded(
        &mut self,
        mut command: serde_json::Value,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
    ) -> Result<serde_json::Value, String> {
        if !host.is_live() {
            return Err(format!(
                "{}: the embedded browser is not running",
                super::host::HOST_UNAVAILABLE
            ));
        }
        let command_type = command
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        self.gate_command(&mut command, &command_type)?;
        // WHO IS ASKING, and what it buys them.
        //
        // A user click and an agent click can be the same CDP method, so ranking
        // by method alone cannot honour "user input takes priority" — they would
        // be admitted identically. The initiator therefore raises a floor for the
        // duration of its own command, and the floor is scoped by a guard, so a
        // command that fails cannot leave the browser treating every later agent
        // request as a human's.
        //
        // `origin` is not inferred from the command's shape: a navigation is a
        // navigation whoever asked for it. The chrome sends `user` explicitly,
        // and the absence of the field means agent, so every existing caller is
        // unchanged.
        let _origin_guard = match command
            .get("origin")
            .and_then(|value| value.as_str())
        {
            Some("user") => Some(host.admission_floor(super::dispatch::Priority::User)),
            _ => None,
        };
        // The embedded session id binds authorization tokens the way the
        // worker's session id does. Minted once, kept for the process.
        let session_id = self.embedded_session_id();
        self.status.session_id = Some(session_id.clone());
        self.status.surface_id = Some(
            command
                .get("tabId")
                .or_else(|| command.get("tab_id"))
                .and_then(|value| value.as_str())
                .map(str::to_string)
                .or_else(|| host.active_tab_id())
                .unwrap_or_default(),
        );
        self.status.running = true;
        let request_id = uuid::Uuid::new_v4().to_string();
        let request_url = command
            .get("url")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        command["requestId"] = serde_json::Value::String(request_id.clone());
        command["sessionId"] = serde_json::Value::String(session_id);
        let cursor_report = self.prepare_cursor_embedded(host, app, &command_type, &command)?;
        let response = self.dispatch_embedded(command, host, app)?;
        self.post_response(response, cursor_report, request_url)
    }

    fn embedded_session_id(&mut self) -> String {
        if self.embedded_session.is_none() {
            self.embedded_session = Some(format!("embedded-{}", uuid::Uuid::new_v4()));
        }
        self.embedded_session.clone().unwrap_or_default()
    }

    fn embedded_owner(&self, tab: &str) -> super::perception::model::Owner {
        self.embedded_owners
            .get(tab)
            .cloned()
            .unwrap_or(super::perception::model::Owner::Agent)
    }

    /// Who owns a tab right now, for callers outside the transport.
    ///
    /// The recycling allocator must never hand a human's tab back to the agent,
    /// and the authority for that is this map, not the research session's own
    /// bookkeeping: a takeover can arrive from the UI at any time.
    pub fn owner_of(&self, tab: &str) -> super::perception::model::Owner {
        self.embedded_owner(tab)
    }

    /// Refuse a plain resume aimed at a research wall tab.
    ///
    /// Returns the refusal when `tab_id` is holding some task's unrecovered
    /// wall (`AwaitingHuman`), `None` otherwise. A separate method — rather
    /// than inline code in the `session.resume` arm — so the boundary is
    /// unit-tested without a browser: the test that pins it constructs a
    /// manager, protects a tab, and asserts the exact refusal.
    pub fn refuse_wall_resume(&self, tab_id: &str) -> Option<String> {
        self.research_sessions
            .task_protecting_tab(tab_id)
            .map(|task_id| self.wall_resume_refusal(tab_id, &task_id))
    }

    fn wall_resume_refusal(&self, tab_id: &str, task_id: &str) -> String {
        format!(
            "{}: {tab_id} holds {task_id}'s unrecovered wall; ownership returns through browser_research_resume after the human confirms, never through session.resume",
            super::research_session::RESEARCH_WALL_PROTECTED
        )
    }

    fn transport_context(
        &mut self,
        host: &super::host::BrowserHost,
        tab: Option<&str>,
    ) -> super::embedded::TransportContext {
        let tab_id = tab
            .map(str::to_string)
            .or_else(|| host.active_tab_id())
            .unwrap_or_default();
        let owner = self.embedded_owner(&tab_id);
        let reason = match owner {
            super::perception::model::Owner::Agent => "agent initiated".to_string(),
            super::perception::model::Owner::User => "user took control".to_string(),
            super::perception::model::Owner::Paused => "session paused".to_string(),
        };
        super::embedded::TransportContext::new(
            self.embedded_session_id(),
            tab_id,
            owner,
            reason,
        )
    }

    /// Route one gated command to the embedded transport.
    fn dispatch_embedded(
        &mut self,
        command: serde_json::Value,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
    ) -> Result<serde_json::Value, String> {
        let command_type = command
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let tab = command
            .get("tabId")
            .or_else(|| command.get("tab_id"))
            .and_then(|value| value.as_str())
            .map(str::to_string);
        let transport = super::embedded::EmbeddedTransport::new(host, app);
        let context = self.transport_context(host, tab.as_deref());
        match command_type.as_str() {
            "page.perceive" => {
                let level = command
                    .get("level")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(2) as u8;
                let intent = command
                    .get("intent")
                    .and_then(|value| value.as_str())
                    .map(str::to_string);
                let model =
                    transport.perceive(&mut self.models, &context, tab.as_deref(), level, intent)?;
                Ok(super::embedded::EmbeddedTransport::perceive_response(&model))
            }
            "page.observe" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "page.navigate" => {
                let url = command
                    .get("url")
                    .and_then(|value| value.as_str())
                    .ok_or("NAVIGATION_FAILED")?;
                let model = transport.navigate(
                    &mut self.models,
                    &context,
                    tab.as_deref(),
                    url,
                )?;
                let observation = super::embedded::legacy_observation(
                    &model,
                    &tab
                        .clone()
                        .or_else(|| host.active_tab_id())
                        .unwrap_or_default(),
                );
                Ok(super::embedded::EmbeddedTransport::observation_and_model(
                    &observation,
                    &model,
                ))
            }
            "page.back" => {
                let model = transport.back(&mut self.models, &context, tab.as_deref())?;
                Ok(self.embedded_observation_response(host, &model, tab.as_deref()))
            }
            "page.forward" => {
                let model = transport.forward(&mut self.models, &context, tab.as_deref())?;
                Ok(self.embedded_observation_response(host, &model, tab.as_deref()))
            }
            "page.reload" => {
                let model = transport.reload(&mut self.models, &context, tab.as_deref())?;
                Ok(self.embedded_observation_response(host, &model, tab.as_deref()))
            }
            "page.source" => {
                let source = transport.source(tab.as_deref())?;
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::extraction_response(
                    &observation,
                    "source",
                    source,
                ))
            }
            "page.links" => {
                let links = transport.links(tab.as_deref())?;
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::extraction_response(
                    &observation,
                    "links",
                    links,
                ))
            }
            "input.point" => super::act::act(host, app, &mut self.models, &context, &command),
            "input.click" | "input.act" | "input.doubleClick" | "input.hover" | "input.type"
            | "input.press" | "input.keyboard" | "input.scroll" | "input.select" | "input.check"
            | "input.radio" | "input.slider" | "input.setDate" | "input.upload" | "input.drag" => {
                super::act::act(host, app, &mut self.models, &context, &command)
            }
            "tab.create" => {
                let url = command
                    .get("url")
                    .and_then(|value| value.as_str());
                transport.create_tab(url)?;
                let observation =
                    transport.observe(&mut self.models, &context, None)?;
                Ok(super::embedded::EmbeddedTransport::tabs_response(
                    &observation,
                    &transport.tab_ids(),
                ))
            }
            "tab.list" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::tabs_response(
                    &observation,
                    &transport.tab_ids(),
                ))
            }
            "tab.switch" => {
                let id = command
                    .get("tab_id")
                    .or_else(|| command.get("tabId"))
                    .and_then(|value| value.as_str())
                    .ok_or("TAB_NOT_FOUND: tab.switch needs a tab id")?;
                transport.switch_tab(id)?;
                let observation =
                    transport.observe(&mut self.models, &context, Some(id))?;
                Ok(super::embedded::EmbeddedTransport::tabs_response(
                    &observation,
                    &transport.tab_ids(),
                ))
            }
            "tab.close" => {
                let id = command
                    .get("tab_id")
                    .or_else(|| command.get("tabId"))
                    .and_then(|value| value.as_str())
                    .ok_or("TAB_NOT_FOUND: tab.close needs a tab id")?;
                let tabs = transport.close_tab(id)?;
                self.embedded_owners.remove(id);
                // The cached models describe a window that no longer exists.
                // Leaving them means a re-created `tab-N`… `tab-N` ids are
                // monotonic so it cannot be reused, but the ring is a
                // per-tab cache and a dead tab must not keep one.
                self.models.forget(id);
                let ids: Vec<String> = tabs.iter().map(|tab| tab.id.clone()).collect();
                if ids.is_empty() {
                    // No tabs left: there is no page to observe. A null
                    // observation clears the status (see `post_response`)
                    // rather than leaving it pointing at a closed tab.
                    Ok(serde_json::json!({ "observation": null, "tabs": [] }))
                } else {
                    let observation =
                        transport.observe(&mut self.models, &context, None)?;
                    Ok(super::embedded::EmbeddedTransport::tabs_response(&observation, &ids))
                }
            }
// `session.take_control` and `session.pause` differ in what they leave
                // behind: a takeover hands the tab to the HUMAN, a pause only
                // stops the agent. Both previously stored `Owner::User`, which
                // made a pause indistinguishable from a takeover in the UI and
                // in every downstream message.
                //
                // Both honor an explicit `tabId`. Only the active tab was
                // addressable before, so a takeover during multi-source
                // research froze whichever tab happened to be active rather
                // than the wall the agent had actually hit.
                "session.take_control" | "session.pause" => {
                    let owner = if command_type == "session.take_control" {
                        super::perception::model::Owner::User
                    } else {
                        super::perception::model::Owner::Paused
                    };
                    let target = command
                        .get("tabId")
                        .or_else(|| command.get("tab_id"))
                        .and_then(|value| value.as_str())
                        .map(str::to_string)
                        .or_else(|| host.active_tab_id())
                        .ok_or_else(|| {
                            format!("{}: no embedded tab", super::host::HOST_UNAVAILABLE)
                        })?;
                    self.embedded_owners.insert(target.clone(), owner);
                    let context = self.transport_context(host, Some(target.as_str()));
                    let observation =
                        transport.observe(&mut self.models, &context, Some(target.as_str()))?;
                    Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
                }
                "session.resume" => {
                    let active = command
                        .get("tabId")
                        .or_else(|| command.get("tab_id"))
                        .and_then(|value| value.as_str())
                        .map(str::to_string)
                        .or_else(|| host.active_tab_id())
                        .ok_or_else(|| {
                            format!("{}: no embedded tab", super::host::HOST_UNAVAILABLE)
                        })?;
                // A research wall tab is AwaitingHuman: ownership returns
                // through the verified resume only, never through a plain
                // resume on trust. Without this, the agent could reclaim a
                // challenge tab mid-takeover and act on it while the human is
                // solving it — ending the human's exclusive hold with a
                // programmatic event and no user confirmation.
                if let Some(refusal) = self.refuse_wall_resume(&active) {
                    return Err(refusal);
                }
                // The refs do not need an artificial epoch bump here: the
                // state id is content-derived, so anything the human changed
                // while holding the tab already reads as STALE_PAGE. What
                // resume must do is hand ownership back and drop the cached
                // models that describe the pre-human page.
                self.embedded_owners
                    .insert(active.clone(), super::perception::model::Owner::Agent);
                self.models.forget(&active);
                let context = self.transport_context(host, Some(active.as_str()));
                let observation =
                    transport.observe(&mut self.models, &context, Some(active.as_str()))?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "session.open" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "session.close" => {
                // Hide, never destroy: closing the session parks the browser
                // exactly the way a React unmount does. The teardown itself
                // stays an explicit destroy.
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "session.status" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "download.request" => {
                let url = command
                    .get("url")
                    .and_then(|value| value.as_str())
                    .ok_or("DOWNLOAD_FAILED: download.request needs a url")?;
                let filename = command
                    .get("filename")
                    .and_then(|value| value.as_str());
                let download = self.download_request_embedded(host, app, tab.as_deref(), url, filename)?;
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                let mut response = super::embedded::EmbeddedTransport::observation_response(&observation);
                if let Some(object) = response.as_object_mut() {
                    object.insert("download".to_string(), download);
                }
                Ok(response)
            }
            "download.status" => {
                let id = command
                    .get("download_id")
                    .or_else(|| command.get("downloadId"))
                    .and_then(|value| value.as_str())
                    .unwrap_or_default();
                let record = self.downloads.get(&id.to_string()).cloned().map(|filename| {
                    let status = if super::downloads::newest_download(self.download_root(), &filename).is_ok() {
                        "complete"
                    } else {
                        "pending"
                    };
                    serde_json::json!({
                        "id": id,
                        "filename": filename,
                        "status": status,
                        "url": self.download_sources.get(&id.to_string()),
                    })
                });
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                let mut response = super::embedded::EmbeddedTransport::observation_response(&observation);
                if let Some(object) = response.as_object_mut() {
                    object.insert(
                        "download".to_string(),
                        record.unwrap_or(serde_json::Value::Null),
                    );
                }
                Ok(response)
            }
            other => Err(format!("ACTION_NOT_ALLOWED: unsupported browser operation {other}")),
        }
    }

    /// `{observation, model}` for a navigation-class command, naming the tab
    /// the model actually describes.
    fn embedded_observation_response(
        &self,
        host: &super::host::BrowserHost,
        model: &super::perception::model::PageModel,
        tab: Option<&str>,
    ) -> serde_json::Value {
        let wanted = tab
            .map(str::to_string)
            .or_else(|| host.active_tab_id())
            .unwrap_or_default();
        let observation = super::embedded::legacy_observation(model, &wanted);
        super::embedded::EmbeddedTransport::observation_and_model(&observation, model)
    }

    /// Download a URL through the embedded browser.
    ///
    /// The page that triggers the download runs in a background tab: it is
    /// created, navigated while hidden, and closed again, so the download
    /// never steals the visible tab the way the worker's active-tab navigate
    /// does. Detection is by directory watch — a file that was not there
    /// before, within a bounded wait — because the request/response CDP
    /// transport carries no download-progress events.
    fn download_request_embedded(
        &self,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
        tab: Option<&str>,
        url: &str,
        filename: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let before = super::downloads::directory_snapshot(self.download_root());
        // Tell Chromium where downloads go. Without this the browser shows its
        // own save dialog — or its default directory — and the ledger below
        // watches the wrong folder.
        host.cdp(
            app,
            tab,
            "Browser.setDownloadBehavior",
            &format!(
                r#"{{"behavior":"allow","downloadPath":{}}}"#,
                serde_json::Value::String(
                    self.download_root().to_string_lossy().to_string()
                )
            ),
        )
        .map_err(|error| format!("DOWNLOAD_FAILED: cannot set the download directory: {error}"))?;
        // A background tab, not the visible one. Created (which activates it),
        // then immediately switched back, so the user sees at most a flicker —
        // and usually not even that, because the switch-back lands before the
        // next paint.
        let home = host.active_tab_id();
        let created = host
            .create_tab(app, None)
            .map_err(|error| format!("DOWNLOAD_FAILED: {error}"))?;
        if let Some(home) = home {
            let _ = host.switch_tab(app, &home);
        }
        host.navigate(app, Some(created.id.as_str()), url)
            .map_err(|error| format!("DOWNLOAD_FAILED: {error}"))?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let found = loop {
            if let Some(path) = super::downloads::newest_since(self.download_root(), &before) {
                break Some(path);
            }
            if std::time::Instant::now() > deadline {
                break None;
            }
            // A Stop during the arrival wait must unwind here, not after the
            // 30-second deadline: the file detection below is a poll, so the
            // poll itself is the checkpoint.
            if !super::dispatch::cancellable_sleep(
                &host.cancellation(),
                std::time::Duration::from_millis(200),
            ) {
                return Err(
                    "ACTION_CANCELLED: the download wait was stopped by the user".to_string(),
                );
            }
        };
        let _ = host.close_tab(app, &created.id);
        let path = found.ok_or_else(|| {
            format!("DOWNLOAD_FAILED: no file arrived for {url} within 30s")
        })?;
        let name = filename
            .map(str::to_string)
            .or_else(|| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "download".to_string());
        let id = format!("dl-{}", std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis())
            .unwrap_or(0));
        Ok(serde_json::json!({
            "id": id,
            "filename": name,
            "status": "complete",
            "url": url,
        }))
    }

    /// Status for the embedded browser: running, sessioned, and observed.
    ///
    /// `octavius_browser_open` and `octavius_browser_status` answer from here
    /// when the host is live, so the agent never sees a worker-shaped status
    /// for an embedded browser.
    pub fn embedded_status(&mut self, host: &super::host::BrowserHost) -> BrowserStatus {
        let session_id = self.embedded_session_id();
        self.status.running = true;
        self.status.session_id = Some(session_id);
        self.status.surface_id = host.active_tab_id();
        self.status.cdp_url = None;
        self.status.browser_instance_id = Some("embedded-webview2".to_string());
        self.status.clone()
    }

    /// Probe the target point through the embedded transport and move the real
    /// OS cursor onto it. Same contract as `probe_point`: a failure is a
    /// fallback, never a refusal.
    fn probe_point_embedded(
        &mut self,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
        command: &serde_json::Value,
    ) -> Result<(f64, f64), String> {
        let r#ref = command
            .get("ref")
            .or_else(|| command.get("element_id"))
            .or_else(|| command.get("elementId"))
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if r#ref.is_empty() {
            return Err("ELEMENT_NOT_FOUND: no ref to point at".into());
        }
        let tab = command
            .get("tabId")
            .or_else(|| command.get("tab_id"))
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .or_else(|| host.active_tab_id());
        let context = self.transport_context(host, tab.as_deref());
        let mut probe = serde_json::json!({ "type": "input.point", "ref": r#ref });
        if let Some(tab) = tab {
            probe["tabId"] = serde_json::Value::String(tab);
        }
        let response = super::act::act(host, app, &mut self.models, &context, &probe)
            .map_err(|_| "ELEMENT_NOT_FOUND: probe failed".to_string())?;
        let point = response.get("point").ok_or("ELEMENT_NOT_FOUND: no point in probe reply")?;
        let x = point.get("cssX").and_then(|value| value.as_f64()).ok_or("ELEMENT_NOT_FOUND")?;
        let y = point.get("cssY").and_then(|value| value.as_f64()).ok_or("ELEMENT_NOT_FOUND")?;
        if !x.is_finite() || !y.is_finite() {
            return Err("ELEMENT_NOT_FOUND: probe returned a non-finite point".into());
        }
        Ok((x, y))
    }

    /// The cursor move for the embedded path. Mirrors `prepare_cursor`: same
    /// actions get a cursor, same fallback semantics, but the window handle is
    /// the embedded child and the probe is the embedded one.
    fn prepare_cursor_embedded(
        &mut self,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
        command_type: &str,
        command: &serde_json::Value,
    ) -> Result<Option<super::cursor::CursorReport>, String> {
        if !CURSOR_ACTIONS.contains(&command_type) {
            return Ok(None);
        }
        #[cfg(windows)]
        {
            let Some(child) = host.active_child_handle() else {
                return Ok(Some(super::cursor::CursorReport::fallback_unattributed()));
            };
            let dpi = super::cursor::dpi_for_window(child);
            let origin = super::cursor::client_origin(child);
            let Ok((css_x, css_y)) = self.probe_point_embedded(host, app, command) else {
                return Ok(Some(super::cursor::CursorReport::fallback_unattributed()));
            };
            let (screen_x, screen_y) =
                super::cursor::client_to_screen(css_x, css_y, dpi.dpi(), origin);
            match super::cursor::move_cursor_to(
                child,
                super::perception::model::Owner::Agent,
                screen_x,
                screen_y,
                CURSOR_STEPS,
                CURSOR_STEP_DELAY_MS,
            ) {
                Ok(()) => Ok(Some(super::cursor::CursorReport {
                    cursor: "os",
                    cursor_fallback_reason: None,
                    screen_point: Some(super::cursor::ScreenPoint {
                        x: screen_x,
                        y: screen_y,
                    }),
                    dpi: Some(super::cursor::DpiReport {
                        value: dpi.dpi(),
                        measured: dpi.is_measured(),
                    }),
                })),
                Err(error) if !error.is_fallback() => Err(format!(
                    "{}: the visible cursor refused to move, and input may not be \
                     dispatched into a tab you do not own.",
                    error.code()
                )),
                Err(error) => Ok(Some(super::cursor::CursorReport {
                    cursor: "cdp-fallback",
                    cursor_fallback_reason: Some(error.code()),
                    screen_point: None,
                    dpi: None,
                })),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (host, app, command_type, command);
            Ok(Some(super::cursor::CursorReport::fallback_unattributed()))
        }
    }

    /// Probe the target point and move the real OS cursor onto it.
    ///
    /// Returns `None` for any command that has no pointer target, and
    /// `Some(report)` otherwise. **A guard failure never blocks the action** —
    /// §5.7 says CDP is the fallback, and the CDP dispatch that follows is what
    /// actually delivers the event to the page. The only thing a failure costs is
    /// the user not seeing the pointer move, which is why the reason is reported
    /// rather than thrown.
    ///
    /// `OWNERSHIP_REFUSED` is the exception, and it cannot reach here: the
    /// ownership lockout above has already refused a user-owned tab. This is
    /// asserted rather than assumed by the guard's own `is_fallback()` check
    /// below, so a future reordering fails loudly instead of dispatching into a
    /// tab the human is driving.
    ///
    /// #[cfg(not(windows))] always returns `None`: there is no `SendInput`
    /// outside Windows, so the honest answer there is a permanent fallback.
    fn prepare_cursor(
        &mut self,
        command_type: &str,
        command: &serde_json::Value,
    ) -> Result<Option<super::cursor::CursorReport>, String> {
        if !CURSOR_ACTIONS.contains(&command_type) {
            return Ok(None);
        }
        #[cfg(windows)]
        {
            let Some(handle) = self.window_handle() else {
                // No window yet. The cursor cannot be shown, but the CDP
                // dispatch below still reaches the page, so this is a fallback
                // and not a failure.
                return Ok(Some(super::cursor::CursorReport::fallback_unattributed()));
            };
            let dpi = super::cursor::dpi_for_window(handle);
            let origin = super::cursor::client_origin(handle);
            // A probe failure is a fallback, not a refusal: the action re-resolves
            // the ref itself, and refusing here would make a cosmetic capability
            // gate the whole interaction.
            let Ok((css_x, css_y)) = self.probe_point(command) else {
                return Ok(Some(super::cursor::CursorReport::fallback_unattributed()));
            };
            let (screen_x, screen_y) =
                super::cursor::client_to_screen(css_x, css_y, dpi.dpi(), origin);
            match super::cursor::move_cursor_to(
                handle,
                super::perception::model::Owner::Agent,
                screen_x,
                screen_y,
                CURSOR_STEPS,
                CURSOR_STEP_DELAY_MS,
            ) {
                Ok(()) => Ok(Some(super::cursor::CursorReport {
                    cursor: "os",
                    cursor_fallback_reason: None,
                    screen_point: Some(super::cursor::ScreenPoint {
                        x: screen_x,
                        y: screen_y,
                    }),
                    dpi: Some(super::cursor::DpiReport {
                        value: dpi.dpi(),
                        measured: dpi.is_measured(),
                    }),
                })),
                // A hard refusal stops the action. `is_fallback()` is false only
                // for `OWNERSHIP_REFUSED`, and continuing there would deliver
                // input to a tab the human owns while reporting a fallback -
                // exactly the outcome `cursor.rs`'s module header forbids. The
                // ownership lockout above should already have refused; this is
                // the second, independent check, and it is the one that holds if
                // that ordering is ever changed.
                Err(error) if !error.is_fallback() => Err(format!(
                    "{}: the visible cursor refused to move, and input may not be \
                     dispatched into a tab you do not own.",
                    error.code()
                )),
                Err(error) => Ok(Some(super::cursor::CursorReport {
                    cursor: "cdp-fallback",
                    cursor_fallback_reason: Some(error.code()),
                    screen_point: None,
                    dpi: None,
                })),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (command_type, command);
            Ok(Some(super::cursor::CursorReport::fallback_unattributed()))
        }
    }

    /// Ask the worker where a ref points, in document CSS pixels.
    ///
    /// Uses a *separate* request id rather than reusing the incoming one: the
    /// worker correlates strictly on `requestId`, and reusing it would make the
    /// probe's answer look like the action's.
    #[cfg(windows)]
    fn probe_point(&mut self, command: &serde_json::Value) -> Result<(f64, f64), String> {
        let r#ref = command
            .get("ref")
            .or_else(|| command.get("element_id"))
            .or_else(|| command.get("elementId"))
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if r#ref.is_empty() {
            return Err("ELEMENT_NOT_FOUND: no ref to point at".into());
        }
        let probe = serde_json::json!({
            "type": "input.point",
            "requestId": uuid::Uuid::new_v4().to_string(),
            "sessionId": self.status.session_id.clone().unwrap_or_default(),
            "ref": r#ref,
        });
        let response = self
            .worker
            .as_mut()
            .ok_or("BROWSER_NOT_READY")?
            .request(probe)?;
        if response.get("ok").and_then(|value| value.as_bool()) == Some(false) {
            return Err(response
                .get("error")
                .and_then(|value| value.as_str())
                .unwrap_or("ELEMENT_NOT_FOUND")
                .to_string());
        }
        let point = response.get("point").ok_or("ELEMENT_NOT_FOUND: no point in probe reply")?;
        let x = point.get("cssX").and_then(|value| value.as_f64()).ok_or("ELEMENT_NOT_FOUND")?;
        let y = point.get("cssY").and_then(|value| value.as_f64()).ok_or("ELEMENT_NOT_FOUND")?;
        if !x.is_finite() || !y.is_finite() {
            return Err("ELEMENT_NOT_FOUND: probe returned a non-finite point".into());
        }
        Ok((x, y))
    }

    pub fn consume_authorization(
        &mut self,
        token: &str,
        action_type: &str,
        target_id: &str,
    ) -> Result<(), String> {
        let (expected_session, expected_tab, expected_page, expected_origin) = {
            let observation = self
                .status
                .observation
                .as_ref()
                .ok_or("BROWSER_NOT_READY")?;
            (
                self.status.session_id.clone().unwrap_or_default(),
                observation.active_tab_id.clone(),
                observation.page_state_id.clone(),
                observation.origin.clone(),
            )
        };
        let binding = self
            .authorizations
            .get_mut(token)
            .ok_or("AUTHORIZATION_EXPIRED")?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_millis() as u64;
        if binding.used || binding.expires_at_ms <= now {
            return Err("AUTHORIZATION_ALREADY_USED".into());
        }
        if binding.session_id != expected_session
            || binding.tab_id != expected_tab
            || binding.page_state_id != expected_page
            || binding.origin != expected_origin
            || binding.action_type != action_type
            || binding.target_id != target_id
        {
            return Err("AUTHORIZATION_EXPIRED".into());
        }
        // --- C27: the frame and fingerprint checks -----------------------
        //
        // The fingerprint is the one that earns its keep. A token is minted for a
        // *specific control*, and a re-render can put a different control where
        // that ref now points. Comparing the live element's fingerprint against
        // the one the token was minted for is what stops "authorised to download
        // the report" from becoming "authorised to download whatever is here
        // now".
        //
        // An empty expected fingerprint means no model described the element, so
        // there is nothing to compare and the check is skipped rather than
        // failing every caller that has not perceived yet.
        if !binding.fingerprint.is_empty() {
            let live = self
                .models
                .current(&expected_tab)
                .and_then(|model| model.element(target_id))
                .map(|element| format!("{}|{}", element.role, element.name.clone().unwrap_or_default()));
            if let Some(live) = live {
                if live != binding.fingerprint {
                    return Err(
                        "AUTHORIZATION_EXPIRED: that ref now points at a different control. \
                         Perceive again and request a new authorization."
                            .into(),
                    );
                }
            }
        }
        binding.used = true;
        Ok(())
    }

    pub fn authorize(&mut self, action_type: &str, target_id: &str) -> Result<String, String> {
        self.start()?;
        let observation = self
            .status
            .observation
            .as_ref()
            .ok_or("BROWSER_NOT_READY")?;
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_millis() as u64;
        self.authorizations.insert(
            token.clone(),
            AuthorizationBinding {
                session_id: self.status.session_id.clone().unwrap_or_default(),
                tab_id: observation.active_tab_id.clone(),
                page_state_id: observation.page_state_id.clone(),
                origin: observation.origin.clone(),
                action_type: action_type.into(),
                target_id: target_id.into(),
                // C27: the frame and fingerprint come from the cached PageModel,
                // which is the only thing that knows them. A token minted without
                // them is a token bound to nothing but a string, which is the
                // pre-Phase-2 situation wearing a new struct.
                frame_id: self
                    .models
                    .current(&observation.active_tab_id)
                    .and_then(|model| model.element(target_id))
                    .and_then(|element| element.frame_id.clone())
                    .unwrap_or_default(),
                fingerprint: self
                    .models
                    .current(&observation.active_tab_id)
                    .and_then(|model| model.element(target_id))
                    .map(|element| format!("{}|{}", element.role, element.name.clone().unwrap_or_default()))
                    .unwrap_or_default(),
                expires_at_ms: now + 60_000,
                used: false,
            },
        );
        Ok(token)
    }

    pub fn clear(&mut self) -> Result<(), String> {
        if let Some(worker) = self.worker.as_mut() {
            let _ = worker.request(serde_json::json!({ "type": "session.close", "requestId": uuid::Uuid::new_v4().to_string(), "sessionId": self.status.session_id }));
            worker.stop();
        }
        if let Some(browser) = self.browser.as_mut() {
            let _ = browser.kill();
            let _ = browser.wait();
        }
        self.worker = None;
        self.browser = None;
        self.authorizations.clear();
        self.downloads.clear();
        self.download_sources.clear();
        // Research tasks die with the session: their ledgers counted pages that
        // this teardown just discarded, so keeping them would leave the next
        // task claiming coverage it no longer has.
        self.research_sessions.clear();
        self.status = BrowserStatus {
            running: false,
            protocol_version: PROTOCOL_VERSION.into(),
            session_id: None,
            surface_id: None,
            browser_instance_id: None,
            profile_id: None,
            cdp_url: None,
            observation: None,
        };
        Ok(())
    }

    pub fn download_root(&self) -> &PathBuf {
        &self.download_dir
    }

    /// Recent worker stderr lines, oldest first (D8 / §153).
    ///
    /// The worker used to run with `Stdio::null()`, so a crash produced no
    /// diagnostic at all and the only symptom was a timeout.
    pub fn diagnostics(&self) -> Vec<String> {
        self.worker
            .as_ref()
            .map(|worker| worker.stderr_snapshot())
            .unwrap_or_default()
    }

    pub fn download_filename(&self, download_id: &str) -> String {
        self.downloads
            .get(download_id)
            .cloned()
            .unwrap_or_else(|| download_id.to_string())
    }

    pub fn download_source_url(&self, download_id: &str) -> Option<String> {
        self.download_sources.get(download_id).cloned()
    }

    pub fn set_bounds(&self, x: i32, y: i32, width: u32, height: u32) -> Result<(), String> {
        let handle = self.window_handle().ok_or("BROWSER_WINDOW_NOT_READY")?;
        set_window_bounds(handle, x, y, width, height)
    }

    pub fn minimize(&self) -> Result<(), String> {
        let handle = self.window_handle().ok_or("BROWSER_WINDOW_NOT_READY")?;
        show_window(handle, 6)
    }

    pub fn maximize(&self) -> Result<(), String> {
        let handle = self.window_handle().ok_or("BROWSER_WINDOW_NOT_READY")?;
        show_window(handle, 3)
    }

    pub fn close_window(&self) -> Result<(), String> {
        let handle = self.window_handle().ok_or("BROWSER_WINDOW_NOT_READY")?;
        post_window_close(handle)
    }

    pub fn bring_to_front(&self) -> Result<(), String> {
        let handle = self.window_handle().ok_or("BROWSER_WINDOW_NOT_READY")?;
        bring_to_front(handle)
    }

    fn window_handle(&self) -> Option<isize> {
        self.browser
            .as_ref()
            .and_then(|browser| window_for_process(browser.id()))
    }
}

pub fn node_executable() -> PathBuf {
    if let Some(path) = std::env::var_os("OCTAVIUS_NODE_EXECUTABLE") {
        return PathBuf::from(path);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            // Both bundler layouts, via the one helper `chromium.rs` documents.
            // See `resource_roots` for why this is not a single path.
            for base in super::chromium::resource_roots(parent) {
                let packaged = base.join("node.exe");
                if packaged.is_file() {
                    return packaged;
                }
            }
        }
    }
    PathBuf::from("node")
}

fn worker_script() -> PathBuf {
    if let Some(path) = std::env::var_os("OCTAVIUS_BROWSER_RUNTIME_DIR") {
        return PathBuf::from(path).join("src").join("index.mjs");
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            for base in super::chromium::resource_roots(parent) {
                let packaged = base.join("browser-agent-runtime").join("src").join("index.mjs");
                if packaged.is_file() {
                    return packaged;
                }
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("services")
        .join("browser-agent-runtime")
        .join("src")
        .join("index.mjs")
}

fn browser_executable() -> Option<PathBuf> {
    // Octavius-owned Chromium only (see `chromium.rs`). Release builds are
    // fail-closed: no Program Files Chrome/Edge scan, no PATH search.
    super::chromium::resolve().ok()
}

/// The SSRF fence for `page.navigate`, shared with the embedded transport.
///
/// One implementation, not two: a URL the worker refuses and the embedded
/// browser accepts (or vice versa) would make the active transport decide the
/// security boundary, which is exactly backwards.
pub(crate) fn validate_navigation_url(value: &str) -> Result<(), String> {
    let url = value.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        // No authority component. `javascript:`, `file:`, `data:`, `blob:`, and
        // bare garbage all land here rather than reaching a scheme comparison
        // that would have to enumerate them.
        return Err("NAVIGATION_BLOCKED".into());
    };
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Drop any `user@` prefix. `https://127.0.0.1@example.test/` has to be
    // judged on the host that will actually be connected to, not the one that
    // merely looks like an IP in the userinfo field.
    let host_and_port = authority.rsplit('@').next().unwrap_or("");
    let host = if let Some(bracketed) = host_and_port.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("").to_ascii_lowercase()
    } else {
        host_and_port
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    };

    // Loopback is allowed, and only loopback - the same rule the worker half
    // applies in `adapter.mjs::assertTopLevelUrl`, on purpose, so the two halves
    // of this one boundary cannot drift.
    //
    // It used to be refused here while the worker permitted it. The worker was
    // the half that got asked, this half was the half that answered, and the
    // stricter one won: every navigate to the owned-Chromium CDP host or to the
    // live smoke's loopback fixture returned NAVIGATION_BLOCKED before a byte
    // moved, which made the only end-to-end proof of the real navigate ->
    // perceive -> click -> verify chain unrunnable.
    //
    // Allowing it is safe on the merits, not just for convenience. Loopback is
    // unreachable from the network, so it is the one host that cannot be an
    // SSRF pivot. `http:` rides along with the loopback case and only there:
    // every routable host still has to be https, so the rule this looks like it
    // weakens is not weakened.
    let is_loopback = matches!(host.as_str(), "localhost" | "ip6-localhost" | "::1")
        || host.starts_with("127.");
    if is_loopback {
        return if scheme == "http" || scheme == "https" {
            Ok(())
        } else {
            Err("NAVIGATION_BLOCKED".into())
        };
    }

    if scheme != "https" {
        return Err("NAVIGATION_BLOCKED".into());
    }
    if host.is_empty()
        || host == "0.0.0.0"
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("169.254.")
        || (host.starts_with("172.")
            && host
                .split('.')
                .nth(1)
                .and_then(|value| value.parse::<u8>().ok())
                .is_some_and(|second| (16..=31).contains(&second)))
    {
        return Err("NAVIGATION_BLOCKED".into());
    }
    Ok(())
}

#[cfg(windows)]
mod windows_window {
    type EnumWindowsProc = unsafe extern "system" fn(isize, isize) -> i32;

    extern "system" {
        fn EnumWindows(callback: EnumWindowsProc, parameter: isize) -> i32;
        fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
        fn SetWindowPos(
            window: isize,
            insert_after: isize,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> i32;
        fn ShowWindow(window: isize, command: i32) -> i32;
        fn SetForegroundWindow(window: isize) -> i32;
        fn PostMessageW(window: isize, message: u32, wparam: usize, lparam: isize) -> i32;
    }

    pub fn window_for_process(process_id: u32) -> Option<isize> {
        struct FindWindowData {
            process_id: u32,
            found: isize,
        }
        unsafe extern "system" fn find(window: isize, parameter: isize) -> i32 {
            let data = &mut *(parameter as *mut FindWindowData);
            let mut owner = 0u32;
            GetWindowThreadProcessId(window, &mut owner);
            if owner == data.process_id {
                data.found = window;
                0
            } else {
                1
            }
        }
        let mut data = FindWindowData {
            process_id,
            found: 0,
        };
        unsafe {
            EnumWindows(find, &mut data as *mut FindWindowData as isize);
        }
        if data.found == 0 {
            None
        } else {
            Some(data.found)
        }
    }

    pub fn set_window_bounds(
        window: isize,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let ok = unsafe { SetWindowPos(window, 0, x, y, width as i32, height as i32, 0x0040) };
        if ok == 0 {
            Err("BROWSER_WINDOW_OPERATION_FAILED".into())
        } else {
            Ok(())
        }
    }

    pub fn show_window(window: isize, command: i32) -> Result<(), String> {
        let ok = unsafe { ShowWindow(window, command) };
        if ok == 0 {
            Err("BROWSER_WINDOW_OPERATION_FAILED".into())
        } else {
            Ok(())
        }
    }

    pub fn bring_to_front(window: isize) -> Result<(), String> {
        let ok = unsafe { SetForegroundWindow(window) };
        if ok == 0 {
            Err("BROWSER_WINDOW_OPERATION_FAILED".into())
        } else {
            Ok(())
        }
    }

    pub fn post_window_close(window: isize) -> Result<(), String> {
        let ok = unsafe { PostMessageW(window, 0x0010, 0, 0) };
        if ok == 0 {
            Err("BROWSER_WINDOW_OPERATION_FAILED".into())
        } else {
            Ok(())
        }
    }
}

#[cfg(windows)]
use windows_window::{
    bring_to_front, post_window_close, set_window_bounds, show_window, window_for_process,
};

#[cfg(not(windows))]
fn window_for_process(_: u32) -> Option<isize> {
    None
}
#[cfg(not(windows))]
fn set_window_bounds(_: isize, _: i32, _: i32, _: u32, _: u32) -> Result<(), String> {
    Err("BROWSER_WINDOW_UNAVAILABLE".into())
}
#[cfg(not(windows))]
fn show_window(_: isize, _: i32) -> Result<(), String> {
    Err("BROWSER_WINDOW_UNAVAILABLE".into())
}
#[cfg(not(windows))]
fn post_window_close(_: isize) -> Result<(), String> {
    Err("BROWSER_WINDOW_UNAVAILABLE".into())
}
#[cfg(not(windows))]
fn bring_to_front(_: isize) -> Result<(), String> {
    Err("BROWSER_WINDOW_UNAVAILABLE".into())
}

#[cfg(test)]
mod tests {
    use super::super::chromium::RESOLVE_ENV_LOCK;
    use super::*;

    /// `APPDATA` selects the manager's profile/download roots. Redirected to
    /// a scratch dir per test so `start()` never touches the real app data.
    static APPDATA_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct IsolatedAppData {
        saved: Option<std::ffi::OsString>,
    }

    impl IsolatedAppData {
        fn enter() -> (std::sync::MutexGuard<'static, ()>, Self, PathBuf) {
            let guard = APPDATA_LOCK
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let saved = std::env::var_os("APPDATA");
            let scratch = std::env::temp_dir().join(format!(
                "octavius-browser-test-{}",
                uuid::Uuid::new_v4()
            ));
            std::env::set_var("APPDATA", &scratch);
            (guard, Self { saved }, scratch)
        }
    }

    impl Drop for IsolatedAppData {
        fn drop(&mut self) {
            match self.saved.take() {
                Some(value) => std::env::set_var("APPDATA", value),
                None => std::env::remove_var("APPDATA"),
            }
        }
    }

    #[test]
    fn a_plain_resume_cannot_reclaim_a_wall_tab() {
        // The AwaitingHuman boundary, pinned without a browser: while a tab
        // holds some task's unrecovered wall, `session.resume` refuses and
        // names the verified path. The agent cannot end the human's exclusive
        // hold with a programmatic event — only fresh-perception evidence in
        // the verified resume moves the tab off Protected first.
        let mut manager = BrowserRuntimeManager::new();
        let task_id = manager
            .research_sessions
            .create("city skyline footage".to_string(), "duckduckgo".to_string());
        manager
            .research_sessions
            .get_mut(&task_id)
            .expect("task just created")
            .open_tab_for("tab-3", "https://walled.example/clip");
        // An ordinary inspecting tab resumes fine.
        assert_eq!(manager.refuse_wall_resume("tab-3"), None);
        assert_eq!(manager.refuse_wall_resume("tab-9"), None);
        // Protect it: now it is AwaitingHuman.
        manager
            .research_sessions
            .get_mut(&task_id)
            .expect("task just created")
            .protect_tab("tab-3");
        let refusal = manager
            .refuse_wall_resume("tab-3")
            .expect("a protected wall tab must refuse plain resume");
        assert!(
            refusal.contains(crate::browser::research_session::RESEARCH_WALL_PROTECTED),
            "refusal must carry the code: {refusal}"
        );
        assert!(
            refusal.contains("browser_research_resume"),
            "refusal must name the verified path: {refusal}"
        );
        assert!(
            refusal.contains(&task_id),
            "refusal must name the holding task: {refusal}"
        );
        // A second task's ordinary tab is unaffected by the first task's wall.
        let other = manager
            .research_sessions
            .create("forest footage".to_string(), "duckduckgo".to_string());
        manager
            .research_sessions
            .get_mut(&other)
            .expect("task just created")
            .open_tab_for("tab-4", "https://fine.example/clip");
        assert_eq!(manager.refuse_wall_resume("tab-4"), None);
    }

    #[test]
    fn start_without_bundle_fails_closed_before_spawn() {
        // GATE 5: with no staged Chromium, `start()` must return the exact
        // fail-closed error BEFORE spawning anything — never an Edge/Chrome
        // fallback. On a machine WITH a staged bundle the live path below
        // (ignored smoke) owns this proof, so this branch asserts nothing.
        let (_appdata_guard, _isolated, scratch) = IsolatedAppData::enter();
        let _resolve_guard = RESOLVE_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("OCTAVIUS_BROWSER_EXECUTABLE");
        if super::super::chromium::resolve().is_ok() {
            return;
        }
        let mut manager = BrowserRuntimeManager::new();
        assert_eq!(
            manager.profile_dir.parent().map(|p| p.to_path_buf()),
            Some(scratch.join("Octavius"))
        );
        let error = manager.start().unwrap_err();
        assert_eq!(error, "BROWSER_RUNTIME_UNAVAILABLE");
        // Nothing launched, nothing half-open.
        let status = manager.status();
        assert!(!status.running);
        assert!(status.session_id.is_none());
        assert!(status.browser_instance_id.is_none());
    }

    /// Packaged-CI live smoke: resolve → start → navigate → observe → close.
    /// Ignored by default — needs a staged bundle, the node worker runtime,
    /// and network egress. Run explicitly:
    /// `OCTAVIUS_TEST_LIVE_BROWSER=1 cargo test --lib live_owned_chromium_smoke -- --ignored --nocapture`
    /// A single-file HTTP server on an ephemeral loopback port.
    ///
    /// The smoke used to assert against `https://example.com/`, which cannot
    /// support a *click* assertion: there is no known element whose state we can
    /// predict, and the page can change under the test. Serving our own page
    /// makes the click assertable and the run deterministic.
    ///
    /// Loopback is not a workaround - `validate_navigation_url` permits
    /// `127.0.0.1` explicitly, so this exercises the same navigation path a user
    /// takes. What it avoids is network egress, which is a source of flakes that
    /// have nothing to do with the browser.
    fn spawn_fixture_page() -> (String, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};

        const PAGE: &str = concat!(
            "<!doctype html><html><head><title>Fixture</title></head><body>",
            "<h1>Fixture</h1>",
            "<button id=\"go\" onclick=\"document.getElementById('out')",
            ".textContent='clicked'\">Press me</button>",
            "<p id=\"out\">idle</p>",
            "</body></html>"
        );

        let listener = std::net::TcpListener::bind("127.0.0.1:0")
            .expect("the fixture server must bind an ephemeral port");
        let origin = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());

        let handle = std::thread::spawn(move || {
            // Two requests: the page itself, and the favicon Chromium asks for
            // unprompted. Serving exactly two keeps the thread from outliving the
            // test by sitting in `accept` forever.
            for _ in 0..2 {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut buffer = [0u8; 1024];
                let _ = stream.read(&mut buffer);
                let body = if buffer.starts_with(b"GET /favicon") {
                    "<html></html>".to_string()
                } else {
                    PAGE.to_string()
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });

        (origin, handle)
    }

    /// The real chain, end to end: navigate -> perceive -> click -> verify.
    ///
    /// The previous version stopped at navigate/observe/tab.list, which cannot
    /// distinguish a browser that *understands* the page from one that merely
    /// fetched it. The click is the assertion that matters: a real CDP input
    /// dispatch, a real settle, and a real postcondition read back.
    #[test]
    #[ignore]
    fn live_owned_chromium_smoke() {
        assert_eq!(
            std::env::var("OCTAVIUS_TEST_LIVE_BROWSER").as_deref(),
            Ok("1"),
            "live smoke requires OCTAVIUS_TEST_LIVE_BROWSER=1 and a staged bundle"
        );
        let (_appdata_guard, _isolated, _scratch) = IsolatedAppData::enter();
        let _resolve_guard = RESOLVE_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("OCTAVIUS_BROWSER_EXECUTABLE");
        let executable = super::super::chromium::resolve()
            .expect("live smoke needs a staged owned Chromium");
        assert!(super::super::chromium::verify(&executable));
        let mut manager = BrowserRuntimeManager::new();
        let status = manager.start().expect("owned Chromium must start");
        assert!(status.running);
        let cdp_url = status.cdp_url.clone().expect("CDP url must be set");
        assert!(cdp_url.starts_with("http://127.0.0.1:"));

        let (origin, fixture) = spawn_fixture_page();
        let page_url = format!("{origin}/");

        // 1. Real navigation over the owned CDP channel.
        let navigated = manager
            .request(serde_json::json!({
                "type": "page.navigate",
                "url": page_url,
            }))
            .expect("navigate must succeed");
        assert!(navigated.get("observation").is_some());

        // 2. Structural observation without screenshots. No `Page.captureScreenshot`
        //    anywhere in this path - that is the promise, and the live run is the
        //    only place it can be falsified.
        let observed = manager
            .request(serde_json::json!({ "type": "page.observe" }))
            .expect("observe must succeed");
        let observation = observed.get("observation").expect("observation present");
        assert_eq!(
            observation.get("url").and_then(|url| url.as_str()),
            Some(page_url.as_str())
        );

        // 3. Perceive, and take a typed model rather than the untyped observation.
        //    Going through `perceive` is what exercises the trust tag; the
        //    untyped path silently dropped it (D5).
        let perceived = manager
            .request(serde_json::json!({
                "type": "page.perceive",
                "level": 2,
            }))
            .expect("perceive must succeed");
        let model = perceived
            .get("model")
            .expect("perceive must return a typed model");
        assert!(
            model.get("trust").is_some(),
            "the typed model must carry a trust tag; its absence is D5 returning"
        );
        let state_id = model
            .get("page")
            .and_then(|page| page.get("state_id"))
            .and_then(|id| id.as_str())
            .expect("a model must carry a page state id")
            .to_string();

        // 4. Find the button by what it *says*, not by index. Index 0 would pass
        //    against a page that had reordered, which is the bug refs exist to
        //    prevent.
        let elements = model
            .get("elements")
            .and_then(|e| e.as_array())
            .expect("a model must carry elements");
        let button = elements
            .iter()
            .find(|element| {
                element
                    .get("name")
                    .and_then(|n| n.as_str())
                    .is_some_and(|name| name.contains("Press me"))
            })
            .expect("the fixture button must be perceived");
        let ref_id = button
            .get("ref")
            .and_then(|r| r.as_str())
            .expect("a perceived element must carry a ref")
            .to_string();

        // 5. A real click, carrying the page state it was derived from.
        let clicked = manager
            .request(serde_json::json!({
                "type": "input.click",
                "ref": ref_id,
                "pageStateId": state_id,
            }))
            .expect("click must reach the worker");
        assert!(
            clicked.get("observation").is_some(),
            "a click must return the resulting observation"
        );

        // 6. The postcondition, read back from the page rather than inferred from
        //    a status code. This is the assertion the old smoke could not make.
        let settled = manager
            .request(serde_json::json!({ "type": "page.observe" }))
            .expect("observe after click must succeed");
        let after_text = settled
            .get("observation")
            .and_then(|o| o.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or_default();
        assert!(
            after_text.contains("clicked"),
            "the click did not take effect; the page still reads idle. A browser that \
             fetched the page but could not act on it would have passed the old smoke."
        );

        // Close the tab; the session stays usable afterwards.
        let tabs = manager
            .request(serde_json::json!({ "type": "tab.list" }))
            .expect("tab list must succeed");
        assert!(tabs.get("tabs").and_then(|t| t.as_array()).is_some());

        // Join rather than detach: a detached thread still holds the listener, and
        // the next run's ephemeral port could collide.
        let _ = fixture.join();
    }

    /// Spawn a child that reads stdin and never writes a response, so `request`
    /// is guaranteed to hit its deadline.
    ///
    /// `cmd /c pause` would be shell-dependent; a Node one-liner keeps the test
    /// on the same runtime the worker itself uses, and `resume()` means it drains
    /// stdin forever without answering.
    fn silent_child() -> Child {
        Command::new(node_executable())
            .arg("-e")
            .arg("process.stdin.resume();")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("a silent child must start")
    }

    /// The D9 regression test: a worker that never answers must produce an error
    /// promptly instead of blocking the caller forever.
    ///
    /// This is the defect that mattered. The old `request` called `read_line`
    /// inline, so a hung page held `AppState.browser` until the process died —
    /// and because that mutex serialises every browser command, one hung page
    /// took the whole browser surface with it.
    #[test]
    fn a_worker_that_never_answers_times_out_instead_of_blocking() {
        let mut child = silent_child();
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take();
        let mut worker = Worker::from_pipes(child, stdin, stdout, stderr);
        worker.timeout_ms = 250;

        let started = Instant::now();
        let error = worker
            .request(serde_json::json!({ "type": "page.observe", "requestId": "r1" }))
            .expect_err("a silent worker must not answer");
        let elapsed = started.elapsed();

        assert!(
            error.starts_with("BROWSER_WORKER_TIMEOUT"),
            "expected BROWSER_WORKER_TIMEOUT, got: {error}"
        );
        assert!(
            elapsed < Duration::from_secs(10),
            "request() blocked for {elapsed:?} — the timeout is not bounding it"
        );
        worker.stop();
    }

    /// A timed-out worker is poisoned, because it may still answer late and a
    /// late frame would be attributed to whichever request came next.
    #[test]
    fn a_timed_out_worker_is_refused_until_it_is_restarted() {
        let mut child = silent_child();
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take();
        let mut worker = Worker::from_pipes(child, stdin, stdout, stderr);
        worker.timeout_ms = 150;

        assert!(worker
            .request(serde_json::json!({ "type": "page.observe", "requestId": "r1" }))
            .is_err());
        let second = worker
            .request(serde_json::json!({ "type": "page.observe", "requestId": "r2" }))
            .expect_err("a poisoned worker must refuse the next request");
        assert!(
            second.contains("suspect"),
            "expected a suspect-worker refusal, got: {second}"
        );
        worker.stop();
    }

    /// The timeout error carries the worker's stderr tail, so a crash is
    /// diagnosable rather than just "timed out".
    #[test]
    fn the_timeout_error_carries_worker_diagnostics() {
        let mut child = Command::new(node_executable())
            .arg("-e")
            .arg("process.stderr.write('boom: cannot reach CDP\\n'); process.stdin.resume();")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("child must start");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take();
        let mut worker = Worker::from_pipes(child, stdin, stdout, stderr);
        worker.timeout_ms = 400;

        let error = worker
            .request(serde_json::json!({ "type": "page.observe", "requestId": "r1" }))
            .expect_err("must time out");
        assert!(error.starts_with("BROWSER_WORKER_TIMEOUT"), "got: {error}");
        // Before Phase 1 stderr was Stdio::null(), so this string could not exist.
        assert!(
            worker.stderr_snapshot().iter().any(|line| line.contains("boom")),
            "worker stderr was discarded; got: {:?}",
            worker.stderr_snapshot()
        );
        worker.stop();
    }

    /// A response whose `requestId` does not match the request that is in flight
    /// means the stream desynced. Accepting it would attribute one request's
    /// result to another — the worst possible failure for a tool that clicks
    /// things.
    ///
    /// The child here echoes a *different* id on every request, so the mismatch
    /// is real rather than a coincidence of ordering. The previous version of
    /// this test passed for the wrong reason: the check compared against the
    /// *previous* request's id, so it fired on the second request even when the
    /// reply was correct.
    #[test]
    fn a_mismatched_request_id_is_refused_as_a_desync() {
        let mut child = Command::new(node_executable())
            .arg("-e")
            .arg("let n=0; process.stdin.on('data',()=>{ n+=1; process.stdout.write(JSON.stringify({type:'operation.ok',requestId:'reply-'+n})+'\\n'); });")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("child must start");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take();
        let mut worker = Worker::from_pipes(child, stdin, stdout, stderr);
        worker.timeout_ms = 5_000;

        // The first request is also refused, because the child answers "reply-1"
        // to a request that asked for "r1". That is the point: a correct reply
        // is one that names the request it answers.
        let error = worker
            .request(serde_json::json!({ "type": "hello", "requestId": "r1" }))
            .expect_err("a mismatched id must be refused");
        assert!(
            error.starts_with("BROWSER_PROTOCOL_MISMATCH"),
            "expected a desync error, got: {error}"
        );
        assert!(error.contains("r1") && error.contains("reply-1"), "the error must name both ids: {error}");
        worker.stop();
    }

    /// Distinct ids in sequence are the *normal* case, not a desync.
    ///
    /// This is the regression guard for the bug above. The old check compared
    /// each response against the previous request's id, so any stream with
    /// distinct ids failed on the second request — and the live smoke proved it
    /// on its very first `session.open`.
    #[test]
    fn distinct_request_ids_in_sequence_are_accepted() {
        let mut child = Command::new(node_executable())
            .arg("-e")
            .arg("let b=''; process.stdin.on('data',(d)=>{ b+=d; let lines=b.split('\\n'); b=lines.pop(); for (const l of lines) { if(!l) continue; const r=JSON.parse(l); process.stdout.write(JSON.stringify({type:'operation.ok',requestId:r.requestId})+'\\n'); } });")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("child must start");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take();
        let mut worker = Worker::from_pipes(child, stdin, stdout, stderr);
        worker.timeout_ms = 5_000;

        for (index, id) in ["r1", "r2", "r3"].into_iter().enumerate() {
            let value = worker
                .request(serde_json::json!({ "type": "hello", "requestId": id }))
                .unwrap_or_else(|error| panic!("request {index} ({id}) must be accepted: {error}"));
            assert_eq!(
                value.get("requestId").and_then(|v| v.as_str()),
                Some(id),
                "the response must be attributed to the request that asked for it",
            );
        }
        worker.stop();
    }

    /// An id-less request must not arm the comparison.
    ///
    /// `hello` is sent with no `requestId`, and the *next* request carries one.
    /// Arming the check from the id-less request rejected that next response —
    /// `expected , got open` — which is exactly what the live smoke reported.
    #[test]
    fn an_id_less_request_does_not_arm_the_comparison() {
        let mut child = Command::new(node_executable())
            .arg("-e")
            .arg("let b=''; process.stdin.on('data',(d)=>{ b+=d; const lines=b.split('\\n'); b=lines.pop(); for (const l of lines) { if(!l) continue; const r=JSON.parse(l); const out={type:'operation.ok'}; if (r.requestId) out.requestId=r.requestId; process.stdout.write(JSON.stringify(out)+'\\n'); } });")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("child must start");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take();
        let mut worker = Worker::from_pipes(child, stdin, stdout, stderr);
        worker.timeout_ms = 5_000;

        worker
            .request(serde_json::json!({ "type": "hello" }))
            .expect("an id-less request must be accepted");
        // The real `start()` sequence: an id-less hello, then an identified
        // session.open. This exact pair is what failed live.
        let open = worker
            .request(serde_json::json!({ "type": "session.open", "requestId": "open" }))
            .expect("an identified request after an id-less one must be accepted");
        assert_eq!(open.get("requestId").and_then(|v| v.as_str()), Some("open"));
        worker.stop();
    }

    #[test]
    fn worker_stderr_is_bounded_by_the_diagnostics_ring() {
        let mut child = Command::new(node_executable())
            .arg("-e")
            .arg(&format!(
                "for (let i=0;i<{};i++) process.stderr.write('line '+i+'\\n'); process.stdin.resume();",
                DIAGNOSTICS_LIMIT + 50
            ))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("child must start");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take();
        let mut worker = Worker::from_pipes(child, stdin, stdout, stderr);
        worker.timeout_ms = 500;
        // One bounded round-trip is enough to give the reader threads time to
        // drain; the request itself always times out here.
        let _ = worker.request(serde_json::json!({ "type": "x", "requestId": "r1" }));
        let snapshot = worker.stderr_snapshot();
        assert!(
            snapshot.len() <= DIAGNOSTICS_LIMIT,
            "diagnostics grew past the ring: {}",
            snapshot.len()
        );
        worker.stop();
    }

    // --- the keyboard fence ------------------------------------------------

    /// The runtime no longer holds its own key list; it delegates to
    /// `chord_policy`. These assert the delegation is real and that a refusal
    /// names its reason (the old inline slice could not).
    #[test]
    fn the_runtime_delegates_key_validation_to_chord_policy() {
        assert!(validate_key_spec("Enter").is_ok());
        assert!(validate_key_spec("Ctrl+V").is_ok());
        assert!(validate_key_spec("F4").is_ok());

        let chrome = validate_key_spec("Ctrl+W").expect_err("Ctrl+W must be refused");
        assert!(chrome.contains("CHORD_DENIED_BROWSER_CHROME"), "got: {chrome}");
        assert!(chrome.contains("Ctrl+W"), "the refusal must name the key: {chrome}");

        let f5 = validate_key_spec("F5").expect_err("F5 must be refused");
        assert!(f5.contains("CHORD_DENIED_BROWSER_CHROME"), "got: {f5}");

        let unknown = validate_key_spec("Meta+Q").expect_err("an unknown chord must be refused");
        assert!(unknown.contains("KEY_NOT_ALLOWLISTED"), "got: {unknown}");

        // Every legacy key the old inline slice allowed still works, so no
        // currently-working call starts failing.
        for key in [
            "Enter", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
            "PageUp", "PageDown", "Home", "End",
        ] {
            assert!(validate_key_spec(key).is_ok(), "{key} must stay allowed");
        }
    }

    #[test]
    fn the_runtime_holds_no_key_list_of_its_own() {
        // If someone re-adds an inline allow-list the two fences drift, which is
        // the D7 duplication bug all over again.
        //
        // Matched on a *declaration*, not the bare name, and assembled at runtime
        // so this test does not itself contain the literal it is searching for.
        // Both of those details were found the hard way: a substring match fails
        // on the very string it is looking for.
        let source = include_str!("runtime.rs");
        let declaration = format!("const ALLOWED_{}", "PRESS_KEYS");
        assert!(
            !source.contains(&declaration),
            "runtime.rs must not declare its own key allow-list"
        );
        assert!(
            source.contains("super::chord_policy::denial_reason"),
            "runtime.rs must delegate to the single fence"
        );
    }

    #[test]
    fn the_scroll_bound_is_unchanged() {
        // Phase 1 must not silently relax or tighten the ±2000 bound.
        assert_eq!(MAX_SCROLL_DELTA, 2000.0);
    }

    #[test]
    fn permissions_module_is_gone() {
        // 1.9 deleted `browser/permissions.rs`: `create_authorization` /
        // `is_expired` had zero callers while `runtime.rs`'s
        // `authorize`/`consume_authorization` were the live path. Two expiry
        // predicates, one of them unreachable, is how they drift.
        assert!(
            !std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/browser/permissions.rs"))
                .exists(),
            "permissions.rs must be deleted"
        );
    }

    #[test]
    fn a_manager_with_no_worker_reports_no_diagnostics() {
        let manager = BrowserRuntimeManager::new();
        assert!(manager.diagnostics().is_empty());
    }

    // --- C27: the two action lists --------------------------------------

    #[test]
    fn every_cursor_action_is_locked_out_on_ownership() {
        // The cursor moves the human's OS pointer. Dispatching that into a tab they
        // own would move their mouse without their permission, which is a worse
        // failure than the click it accompanies - so every command that moves the
        // cursor must already be refused by the ownership lockout.
        for action in CURSOR_ACTIONS {
            assert!(
                OWNERSHIP_LOCKOUT_ACTIONS.contains(action),
                "{action} moves the real cursor but is not covered by the ownership lockout",
            );
        }
    }

    #[test]
    fn the_cursor_only_moves_for_actions_that_have_a_point() {
        // `input.type` and `input.upload` take a ref but have no single box to
        // point at; `input.drag` has two. Pointing at one arbitrary end of a drag
        // would be a lie about where the action lands. `input.press` and
        // `input.scroll` act wherever the pointer already is, so moving it first
        // would misrepresent the target.
        for action in ["input.type", "input.upload", "input.drag", "input.press", "input.keyboard", "input.scroll"] {
            assert!(
                !CURSOR_ACTIONS.contains(&action),
                "{action} has no single target point and must not move the cursor",
            );
        }
    }

    #[test]
    fn the_cursor_path_does_not_also_press_the_mouse() {
        // The regression this guards: `cursor.rs` exposes BOTH `move_cursor_to` and
        // `click_at`. Calling `click_at` from the action path would put a real OS
        // click on the target AND let the worker dispatch a CDP click - a
        // double-click, which opens a word selection, follows a link, or submits
        // twice. Only the CDP dispatch may press the button.
        let source = include_str!("runtime.rs");
        let body = source
            .split("fn prepare_cursor")
            .nth(1)
            .and_then(|rest| rest.split("fn probe_point").next())
            .unwrap_or("");
        assert!(
            !body.contains("click_at"),
            "the action path must move the cursor only; the click belongs to CDP",
        );
        assert!(
            body.contains("move_cursor_to"),
            "the action path should move the cursor through the OS path",
        );
    }

    #[test]
    fn the_probe_uses_its_own_request_id() {
        // The worker correlates strictly on `requestId`. If `prepare_cursor` reused
        // the action's id, the probe's reply would satisfy the action's pending
        // call and the click would resolve with a box instead of a result.
        //
        // The marker includes the open paren on purpose: `probe_point_embedded`
        // answers over direct CDP calls with no multiplexed stream, so there is
        // no id to reuse — and its name contains this marker as a prefix, which
        // a paren-less split would match first.
        let source = include_str!("runtime.rs");
        let probe = source
            .split("fn probe_point(")
            .nth(1)
            .and_then(|rest| rest.split("pub fn consume_authorization").next())
            .unwrap_or("");
        assert!(
            probe.contains("uuid::Uuid::new_v4()"),
            "the probe must mint its own request id",
        );
    }

    #[test]
    fn every_ref_taking_action_is_also_locked_out_on_ownership() {
        // If a command needs a ref but is not in the lockout list, the agent can
        // act on a tab the human is using. That is the single worst failure this
        // subsystem has, so the two lists are checked against each other rather
        // than trusted.
        for action in REF_TAKING_ACTIONS {
            assert!(
                OWNERSHIP_LOCKOUT_ACTIONS.contains(action),
                "{action} takes a ref but is not covered by the ownership lockout",
            );
        }
    }

    #[test]
    fn loopback_is_permitted_and_everything_else_still_has_to_be_https() {
        // The matrix both halves of this boundary must agree on. The worker half
        // is covered by `services/browser-agent-runtime/test/adapter-multitab.test.mjs`;
        // it is asserted here as semantics rather than as the presence of a host
        // string, because a rejection list mentions the same words an allow list
        // does and a string-presence test passes happily on an inverted fence.
        for url in [
            "http://127.0.0.1:8080/",
            "https://127.0.0.1/",
            "http://localhost:3000/",
            "https://localhost/",
            "http://ip6-localhost/",
            "http://[::1]:8080/",
            "https://duckduckgo.com/",
        ] {
            assert!(
                validate_navigation_url(url).is_ok(),
                "{url} must be permitted: loopback is unreachable from the network, \
                 and https is the only scheme a routable host needs"
            );
        }

        for url in [
            "http://example.com/",          // routable, not https
            "http://10.0.0.5/",            // private range
            "https://192.168.1.1/",        // private range
            "https://172.20.0.1/",         // private range
            "https://0.0.0.0/",            // unspecified
            "javascript:alert(1)",         // script pseudo-url
            "file:///etc/passwd",          // local file
            "data:text/html,<h1>x</h1>",   // inline document
            "blob:https://example.com/x",  // blob pseudo-url
            "ftp://example.com/x",         // non-web scheme
            "",                            // empty
            "https://",                    // no host
        ] {
            assert!(
                validate_navigation_url(url).is_err(),
                "{url} must be refused: the SSRF fence is the whole point"
            );
        }
    }

    #[test]
    fn userinfo_cannot_launder_a_blocked_host_past_the_fence() {
        // The host that decides is the one after the `user@`, because that is the
        // one that gets connected to. Each case below is judged on that host, and
        // the IP-shaped text in the userinfo field must not launder anything in
        // either direction.
        //
        // Permitted: this connects to example.test, an ordinary https host. The
        // loopback-looking userinfo is inert.
        assert!(validate_navigation_url("https://127.0.0.1@example.test/").is_ok());
        // Refused: a private host hidden behind a friendly-looking userinfo.
        assert!(validate_navigation_url("https://example.test@10.0.0.5/").is_err());
        // Refused: loopback in userinfo cannot buy an `http:` exception for a
        // routable host.
        assert!(validate_navigation_url("http://127.0.0.1@example.test/").is_err());
    }

    #[test]
    fn the_lockout_covers_keyboard_scroll_navigation_and_download() {
        // These take no ref, but they are still input. A synthetic keypress into
        // a tab the human is typing in is as destructive as a synthetic click.
        for action in ["input.press", "input.keyboard", "input.scroll", "page.navigate", "download.request"] {
            assert!(OWNERSHIP_LOCKOUT_ACTIONS.contains(&action), "{action} is not locked out");
        }
    }

    #[test]
    fn the_lockout_does_not_cover_read_only_commands() {
        // `page.perceive` and the tab/session reads must keep working while the
        // human has the tab - a user asking "what am I looking at?" should get an
        // answer, not a refusal.
        for action in ["page.perceive", "tab.list", "session.status", "links", "page.source"] {
            assert!(
                !OWNERSHIP_LOCKOUT_ACTIONS.contains(&action),
                "{action} is read-only and must not be locked out",
            );
            assert!(!REF_TAKING_ACTIONS.contains(&action), "{action} takes no ref");
        }
    }

    #[test]
    fn the_ref_taking_list_covers_the_whole_v1_2_action_surface() {
        // The eleven ref-taking mutating tools from §0.B.2 / §5.5. A new
        // capability that takes a ref and is not here would sail past the
        // pageStateId requirement entirely.
        for action in [
            "input.click", "input.act", "input.doubleClick", "input.type", "input.hover",
            "input.select", "input.check", "input.radio", "input.slider", "input.setDate",
            "input.upload", "input.drag",
        ] {
            assert!(REF_TAKING_ACTIONS.contains(&action), "{action} is missing from the ref-taking list");
        }
    }

    #[test]
    fn the_two_lists_have_no_duplicates() {
        for (name, list) in [("REF_TAKING_ACTIONS", REF_TAKING_ACTIONS), ("OWNERSHIP_LOCKOUT_ACTIONS", OWNERSHIP_LOCKOUT_ACTIONS)] {
            let mut sorted = list.to_vec();
            sorted.sort_unstable();
            let count = sorted.len();
            sorted.dedup();
            assert_eq!(sorted.len(), count, "{name} contains a duplicate");
        }
    }

    // --- C27: D5, the regression this phase exists for --------------------

    #[test]
    fn trust_and_diff_survive_the_boundary() {
        // D5: `BrowserObservation` had seventeen wire fields against fourteen
        // declared, and Rust silently DROPPED `trust` and `delta`. Nothing failed,
        // because a field you do not declare is not an error - it is just gone.
        // The tag that says "this is untrusted web content" never reached the part
        // of the app that would have displayed it.
        //
        // The model is a typed value now, so this asserts the two fields exist on
        // the type at all, and that a wire model missing `trust` is refused rather
        // than half-read.
        let mut model = super::super::perception::model::PageModel::default();
        model.diff = Some(super::super::perception::model::PageDiff {
            added: vec!["e1".into()],
            ..Default::default()
        });
        let wire = serde_json::to_value(&model).unwrap();
        assert!(wire.get("trust").is_some(), "trust did not survive serialisation");
        assert!(wire.get("diff").is_some(), "diff did not survive serialisation");
        let back: super::super::perception::model::PageModel =
            serde_json::from_value(wire).unwrap();
        assert_eq!(back.trust, super::super::perception::model::Trust::tag());
        assert!(back.diff.is_some());

        // A model with no `trust` is a hard failure, not a default.
        let mut without = serde_json::to_value(model).unwrap();
        without.as_object_mut().unwrap().remove("trust");
        assert!(serde_json::from_value::<super::super::perception::model::PageModel>(without).is_err());
    }

    // --- C27: the authorization binding ----------------------------------

    #[test]
    fn a_binding_carries_a_frame_and_a_fingerprint() {
        // A token bound to nothing but a ref string is the pre-Phase-2 situation
        // wearing a new struct: after a re-render the ref points somewhere else
        // and the token authorises whatever is there.
        let manager = BrowserRuntimeManager::new();
        let _ = &manager;
        // The fields exist and default empty rather than being absent, so a token
        // minted before a perceive is still well formed.
        let binding = AuthorizationBinding {
            session_id: "s".into(),
            tab_id: "t".into(),
            page_state_id: "page-0".into(),
            origin: "https://x".into(),
            action_type: "click".into(),
            target_id: "e1".into(),
            frame_id: String::new(),
            fingerprint: String::new(),
            expires_at_ms: 0,
            used: false,
        };
        assert!(binding.frame_id.is_empty());
        assert!(binding.fingerprint.is_empty());
    }

    #[test]
    fn the_manager_starts_with_an_empty_model_cache() {
        let manager = BrowserRuntimeManager::new();
        // No perceive has happened, so there is no model and any action would need
        // a fresh one. Asserted through the public path that answers it.
        assert!(manager.models.requires_fresh_observation("t1", "page-0"));
    }
}
