//! Minimal blocking CDP client over `tungstenite`.
//!
//! This is the entire browser-management transport for Agent X: discovery of
//! targets, per-target sessions, and browser-level commands. It deliberately
//! mirrors the old `octavius_cef_*` JSON shapes so `chromium_host` can keep
//! the upper-layer contract unchanged: every call returns the raw `result`
//! member of the CDP JSON-RPC response, serialized.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

/// One discovered CDP target (a tab, worker, or the browser itself).
#[derive(Debug, Clone)]
pub struct TargetInfo {
    pub id: String,
    pub kind: String,
    pub url: String,
    pub title: String,
    pub websocket_url: String,
}

impl TargetInfo {
    pub fn is_page(&self) -> bool {
        self.kind == "page"
    }
}

fn http_get_json(port: u16, path: &str) -> Result<serde_json::Value, String> {
    use std::io::{Read, Write};
    let addr = format!("127.0.0.1:{port}");
    let mut socket_addrs = addr.to_socket_addrs().map_err(|e| e.to_string())?;
    let address = socket_addrs.next().ok_or("no address")?.clone();
    let mut stream = TcpStream::connect_timeout(
        &address,
        Duration::from_millis(1500),
    )
    .map_err(|e| format!("connect {path}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_millis(3000)))
        .ok();
    stream
        .set_write_timeout(Some(Duration::from_millis(1500)))
        .ok();
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .map_err(|e| format!("write {path}: {e}"))?;
    // Read headers first, then exactly Content-Length body bytes. The old code
    // used read_to_string (read-to-EOF): if the DevTools server keeps the
    // connection open, that blocks until timeout and discards valid bytes.
    let mut raw: Vec<u8> = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        match stream.read(&mut tmp) {
            Ok(0) => break raw.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4),
            Ok(n) => {
                raw.extend_from_slice(&tmp[..n]);
                if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break Some(i + 4);
                }
                if raw.len() > 65536 {
                    return Err(format!("headers too large from {path}"));
                }
            }
            Err(e) => {
                if raw.windows(4).any(|w| w == b"\r\n\r\n") {
                    break raw.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4);
                }
                return Err(format!("read headers {path}: {e}"));
            }
        }
    };
    let header_end = header_end.ok_or_else(|| format!("no http headers from {path}"))?;
    let header_text = String::from_utf8_lossy(&raw[..header_end]);
    let status_line = header_text.lines().next().unwrap_or("");
    if !status_line.contains(" 200 ") {
        return Err(format!("{path} status: {status_line}"));
    }
    let content_len: Option<usize> = header_text
        .lines()
        .skip(1)
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("content-length") {
                v.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .next();
    let mut body = raw[header_end..].to_vec();
    if let Some(len) = content_len {
        while body.len() < len {
            match stream.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => body.extend_from_slice(&tmp[..n]),
                Err(e) => {
                    if body.len() >= len {
                        break;
                    }
                    return Err(format!("read body {path}: have {} want {len}: {e}", body.len()));
                }
            }
        }
        body.truncate(len);
    } else {
        // Close-delimited: take what arrived within the deadline.
        loop {
            match stream.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => body.extend_from_slice(&tmp[..n]),
                Err(_) => break,
            }
        }
    }
    let text = String::from_utf8_lossy(&body);
    let text = text.trim();
    serde_json::from_str::<serde_json::Value>(text).map_err(|e| {
        let snippet: String = text.chars().take(160).collect();
        format!("bad json from {path}: {e} body={snippet:?}")
    })
}

fn ws_of(
    url: &str,
) -> Result<WebSocket<MaybeTlsStream<TcpStream>>, String> {
    let (socket, _response) =
        connect(url).map_err(|e| format!("ws connect {url}: {e}"))?;
    Ok(socket)
}

/// A JSON-RPC session over one websocket: one reader thread demultiplexes
/// responses (routed by id) and events (routed to an event handler).
struct Session {
    pending: Arc<Mutex<HashMap<u64, mpsc::Sender<serde_json::Value>>>>,
    outbox: mpsc::Sender<String>,
    next_id: Arc<AtomicU64>,
}

impl Session {
    fn connect(url: &str, events: mpsc::Sender<serde_json::Value>) -> Result<Self, String> {
        let mut ws = ws_of(url)?;
        // A short read timeout lets the reader thread service the outbound
        // queue between reads: it is both the reader and the sole writer.
        if let MaybeTlsStream::Plain(tcp) = ws.get_mut() {
            tcp.set_read_timeout(Some(Duration::from_millis(50))).ok();
        }
        let (out_tx, out_rx) = mpsc::channel::<String>();
        let pending: Arc<Mutex<HashMap<u64, mpsc::Sender<serde_json::Value>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let pending_reader = Arc::clone(&pending);
        thread::spawn(move || loop {
            match ws.read() {
                Ok(Message::Text(text)) => {
                    let value: serde_json::Value = match serde_json::from_str(&text) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    if let Some(id) = value.get("id").and_then(|v| v.as_u64()) {
                        let mut guard = pending_reader.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(sender) = guard.remove(&id) {
                            let _ = sender.send(value);
                        }
                    } else if value.get("method").is_some() {
                        let _ = events.send(value);
                    }
                }
                Ok(Message::Binary(bin)) => {
                    // Ignore non-text frames; Chromium speaks JSON text.
                    let _ = bin;
                }
                Ok(Message::Ping(payload)) => {
                    let _ = ws.send(Message::Pong(payload));
                }
                Ok(Message::Pong(_)) => {}
                Ok(Message::Frame(_)) => continue,
                Ok(Message::Close(_)) => break,
                Err(tungstenite::Error::Io(error))
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => break,
            }
            // Drain queued outbound frames so a single reader thread can also
            // be the sole writer.
            while let Ok(out) = out_rx.try_recv() {
                if ws.send(Message::Text(out)).is_err() {
                    return;
                }
            }
        });
        Ok(Self {
            pending,
            outbox: out_tx,
            next_id: Arc::new(AtomicU64::new(0)),
        })
    }

    fn send(&self, method: &str, params: Option<&serde_json::Value>) -> Result<mpsc::Receiver<serde_json::Value>, String> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let mut request = serde_json::json!({"id": id, "method": method});
        if let Some(params) = params {
            request["params"] = params.clone();
        }
        let (tx, rx) = mpsc::channel();
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, tx);
        self.outbox
            .send(request.to_string())
            .map_err(|_| "session closed".to_string())?;
        Ok(rx)
    }

    fn call(&self, method: &str, params: Option<&serde_json::Value>, timeout: Duration) -> Result<serde_json::Value, String> {
        let rx = self.send(method, params)?;
        rx.recv_timeout(timeout)
            .map_err(|_| format!("{method}: timed out"))
    }
}

/// The CDP transport. One browser-level session receives target/download
/// events; per-target sessions are opened lazily and cached.
pub struct CdpClient {
    pub port: u16,
    download_dir: std::path::PathBuf,
    browser: Mutex<Option<Session>>,
    browser_events: mpsc::Sender<serde_json::Value>,
    targets: Mutex<HashMap<String, Session>>,
}

impl CdpClient {
    pub fn new(
        port: u16,
        browser_events: mpsc::Sender<serde_json::Value>,
        download_dir: std::path::PathBuf,
    ) -> Self {
        Self {
            port,
            download_dir,
            browser: Mutex::new(None),
            browser_events,
            targets: Mutex::new(HashMap::new()),
        }
    }

    /// GET /json/version — the browser-level identity and WS endpoint.
    pub fn version(&self) -> Result<serde_json::Value, String> {
        http_get_json(self.port, "/json/version")
    }

    /// True when the CDP endpoint answers.
    pub fn probe(port: u16) -> bool {
        http_get_json(port, "/json/version").is_ok()
    }

    /// Probe with the failure reason, for diagnostics (ensure logs this).
    pub fn probe_error(port: u16) -> Option<String> {
        http_get_json(port, "/json/version").err()
    }

    /// Open the browser-level session immediately so target and download
    /// events flow before the first browser command.
    pub fn start_event_stream(&self) -> Result<(), String> {
        self.ensure_browser()
    }

    /// GET /json/list — every live target.
    pub fn list_targets(&self) -> Vec<TargetInfo> {
        let value = match http_get_json(self.port, "/json/list") {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };
        value
            .as_array()
            .map(|array| {
                array
                    .iter()
                    .map(|t| TargetInfo {
                        id: t.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        kind: t
                            .get("type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("other")
                            .to_string(),
                        url: t.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        title: t.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        websocket_url: t
                            .get("webSocketDebuggerUrl")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn ensure_browser(&self) -> Result<(), String> {
        let mut guard = self.browser.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let version = self.version()?;
        let ws_url = version
            .get("webSocketDebuggerUrl")
            .and_then(|v| v.as_str())
            .ok_or("no browser websocket")?;
        let session = Session::connect(ws_url, self.browser_events.clone())?;
        // Discover every target, and ask for downloads to be routed to us.
        session.call(
            "Target.setDiscoverTargets",
            Some(&serde_json::json!({"discover": true})),
            Duration::from_millis(5000),
        )?;
        let _ = session.call(
            "Browser.setDownloadBehavior",
            Some(&serde_json::json!({"behavior": "allow", "downloadPath": self.download_dir.to_string_lossy()})),
            Duration::from_millis(5000),
        );
        *guard = Some(session);
        Ok(())
    }

    fn browser_call(&self, method: &str, params: Option<&serde_json::Value>, timeout: Duration) -> Result<serde_json::Value, String> {
        self.ensure_browser()?;
        let guard = self.browser.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .as_ref()
            .ok_or("browser session unavailable")?
            .call(method, params, timeout)
    }

    fn ensure_target_session(&self, target: &TargetInfo) -> Result<(), String> {
        let mut guard = self.targets.lock().unwrap_or_else(|e| e.into_inner());
        if guard.contains_key(&target.id) {
            return Ok(());
        }
        let (event_tx, event_rx) = mpsc::channel();
        let session = Session::connect(&target.websocket_url, event_tx)?;
        session.call("Page.enable", None, Duration::from_millis(5000))?;
        session.call("Runtime.enable", None, Duration::from_millis(5000))?;
        session.call("DOM.enable", None, Duration::from_millis(5000))?;
        session.call("Network.enable", None, Duration::from_millis(5000))?;
        // Flatten auto-attach: child targets (and the page-level download
        // attribution path) report through Target.attachedToTarget, whose
        // sessionId→targetId pairs feed the host's frame_to_tab index (§23).
        session.call(
            "Target.setAutoAttach",
            Some(&serde_json::json!({
                "autoAttach": true,
                "waitForDebuggerOnStart": false,
                "flatten": true,
            })),
            Duration::from_millis(5000),
        )?;
        session.call(
            "Page.addScriptToEvaluateOnNewDocument",
            Some(&serde_json::json!({
                "source": "window.__octaviusUserInput = false; window.__octaviusUserInputBound = false;"
            })),
            Duration::from_millis(5000),
        )?;
        // Forward target-level events (e.g. Fetch.authRequired) to the shared
        // browser event channel so the host can observe them.
        let shared = self.browser_events.clone();
        thread::spawn(move || while let Ok(value) = event_rx.recv() {
            let _ = shared.send(value);
        });
        guard.insert(target.id.clone(), session);
        Ok(())
    }

    /// Call a method against a page target. Returns the raw `result` member
    /// of the JSON-RPC response, serialized — the shape every CEF-era caller
    /// already parses.
    pub fn call(&self, target_id: Option<&str>, method: &str, params: &str, timeout: Duration) -> Result<String, String> {
        let parsed: Option<serde_json::Value> = serde_json::from_str(params).ok();
        let response = match target_id {
            Some(id) => {
                let target = self
                    .list_targets()
                    .into_iter()
                    .find(|t| t.id == id && t.is_page())
                    .ok_or_else(|| format!("{id}: no such page target"))?;
                self.ensure_target_session(&target)?;
                let guard = self.targets.lock().unwrap_or_else(|e| e.into_inner());
                guard
                    .get(&target.id)
                    .ok_or("session dropped")?
                    .call(method, parsed.as_ref(), timeout)?
            }
            None => {
                // Active-tab default: the first page target with a page URL.
                let target = self
                    .list_targets()
                    .into_iter()
                    .find(|t| t.is_page())
                    .ok_or("no page target")?;
                self.ensure_target_session(&target)?;
                let guard = self.targets.lock().unwrap_or_else(|e| e.into_inner());
                guard
                    .get(&target.id)
                    .ok_or("session dropped")?
                    .call(method, parsed.as_ref(), timeout)?
            }
        };
        if let Some(error) = response.get("error") {
            return Err(format!("{method}: {}", serde_json::to_string(error).unwrap_or_else(|_| "error".into())));
        }
        Ok(response
            .get("result")
            .map(|r| r.to_string())
            .unwrap_or_else(|| "{}".to_string()))
    }

    pub fn create_target(&self, url: &str) -> Result<String, String> {
        let response = self.browser_call(
            "Target.createTarget",
            Some(&serde_json::json!({"url": url})),
            Duration::from_millis(5000),
        )?;
        response
            .get("result")
            .and_then(|r| r.get("targetId"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| "createTarget: no targetId".to_string())
    }

    pub fn close_target(&self, target_id: &str) -> Result<(), String> {
        self.browser_call(
            "Target.closeTarget",
            Some(&serde_json::json!({"targetId": target_id})),
            Duration::from_millis(5000),
        )?;
        Ok(())
    }

    pub fn activate_target(&self, target_id: &str) -> Result<(), String> {
        self.browser_call(
            "Target.activateTarget",
            Some(&serde_json::json!({"targetId": target_id})),
            Duration::from_millis(5000),
        )?;
        Ok(())
    }

    pub fn browser_version_string(&self) -> Result<String, String> {
        let version = self.version()?;
        Ok(version
            .get("Browser")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string())
    }
}
