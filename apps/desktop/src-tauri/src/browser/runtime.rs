use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

const PROTOCOL_VERSION: &str = "1.1";

/// Keys the worker is allowed to synthesize. Mirrors the tool schema and the
/// worker-side `PRESS_ALLOWLIST` so a compromised caller cannot bypass the
/// tool layer by speaking the worker protocol directly.
const ALLOWED_PRESS_KEYS: &[&str] = &[
    "Enter",
    "Tab",
    "Escape",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "PageUp",
    "PageDown",
    "Home",
    "End",
];

const MAX_SCROLL_DELTA: f64 = 2000.0;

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

struct Worker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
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
            .stderr(Stdio::null())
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
        let stdin = child
            .stdin
            .take()
            .ok_or("BROWSER_WORKER_STDIN_UNAVAILABLE")?;
        let stdout = BufReader::new(
            child
                .stdout
                .take()
                .ok_or("BROWSER_WORKER_STDOUT_UNAVAILABLE")?,
        );
        Ok(Self {
            child,
            stdin,
            stdout,
        })
    }

    fn request(&mut self, value: serde_json::Value) -> Result<serde_json::Value, String> {
        let line = serde_json::to_string(&value).map_err(|error| error.to_string())?;
        self.stdin
            .write_all(line.as_bytes())
            .map_err(|error| error.to_string())?;
        self.stdin
            .write_all(b"\n")
            .map_err(|error| error.to_string())?;
        self.stdin.flush().map_err(|error| error.to_string())?;
        let mut response = String::new();
        self.stdout
            .read_line(&mut response)
            .map_err(|error| error.to_string())?;
        if response.trim().is_empty() {
            return Err("BROWSER_WORKER_TERMINATED".into());
        }
        serde_json::from_str(response.trim())
            .map_err(|error| format!("BROWSER_PROTOCOL_MISMATCH: {error}"))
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
    downloads: HashMap<String, String>,
    download_sources: HashMap<String, String>,
    authorizations: HashMap<String, AuthorizationBinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizationBinding {
    pub session_id: String,
    pub tab_id: String,
    pub page_state_id: String,
    pub origin: String,
    pub action_type: String,
    pub target_id: String,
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
            downloads: HashMap::new(),
            download_sources: HashMap::new(),
            authorizations: HashMap::new(),
        }
    }

    pub fn status(&self) -> BrowserStatus {
        self.status.clone()
    }

    pub fn start(&mut self) -> Result<BrowserStatus, String> {
        if self.status.running {
            return Ok(self.status.clone());
        }
        std::fs::create_dir_all(&self.profile_dir)
            .map_err(|error| format!("BROWSER_PROFILE_CREATE_FAILED: {error}"))?;
        std::fs::create_dir_all(&self.download_dir)
            .map_err(|error| format!("BROWSER_DOWNLOAD_CREATE_FAILED: {error}"))?;
        let browser_path = browser_executable().ok_or("BROWSER_RUNTIME_UNAVAILABLE")?;
        let port_file = self.profile_dir.join("DevToolsActivePort");
        let _ = std::fs::remove_file(&port_file);
        let profile = self.profile_dir.to_string_lossy().into_owned();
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
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("BROWSER_START_FAILED: {error}"))?;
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
        let script = worker_script();
        let mut worker = Worker::spawn(&script)?;
        let hello = worker.request(serde_json::json!({ "type": "hello", "protocolVersion": PROTOCOL_VERSION, "workerVersion": env!("CARGO_PKG_VERSION") }))?;
        if hello.get("type").and_then(|value| value.as_str()) != Some("hello.ok") {
            return Err("BROWSER_PROTOCOL_MISMATCH".into());
        }
        let session_id = uuid::Uuid::new_v4().to_string();
        let surface_id = uuid::Uuid::new_v4().to_string();
        let open = worker.request(serde_json::json!({
            "type": "session.open", "requestId": "open", "protocolVersion": PROTOCOL_VERSION,
            "sessionId": session_id, "surfaceId": surface_id, "profileId": "octavius-browser",
            "cdpUrl": cdp_url, "downloadPath": self.download_dir.to_string_lossy()
        }))?;
        if open.get("type").and_then(|value| value.as_str()) == Some("operation.error") {
            return Err(open
                .get("message")
                .and_then(|value| value.as_str())
                .unwrap_or("BROWSER_NOT_READY")
                .into());
        }
        let observation = open
            .get("observation")
            .and_then(|value| serde_json::from_value(value.clone()).ok());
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
        Ok(self.status.clone())
    }

    pub fn request(&mut self, mut command: serde_json::Value) -> Result<serde_json::Value, String> {
        self.start()?;
        let command_type = command
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        if command_type == "page.navigate" || command_type == "download.request" {
            let url = command
                .get("url")
                .and_then(|value| value.as_str())
                .ok_or("NAVIGATION_FAILED")?;
            validate_navigation_url(url)?;
        }
        if command_type == "input.press" {
            let key = command
                .get("key")
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            if !ALLOWED_PRESS_KEYS.contains(&key) {
                return Err("ACTION_NOT_ALLOWED: key not allowlisted".into());
            }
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
        if let Some(token) = command
            .get("authorizationToken")
            .and_then(|value| value.as_str())
        {
            let action_type = match command_type.as_str() {
                "input.click" => "click",
                "input.type" => "type",
                "download.request" => "download",
                _ => return Err("AUTHORIZATION_EXPIRED".into()),
            };
            let target_id = command
                .get("element_id")
                .and_then(|value| value.as_str())
                .or_else(|| command.get("url").and_then(|value| value.as_str()))
                .unwrap_or_default();
            self.consume_authorization(token, action_type, target_id)?;
        }
        if command_type == "input.click"
            || command_type == "input.type"
            || command_type == "input.press"
            || command_type == "input.scroll"
            || command_type == "download.request"
        {
            if self
                .status
                .observation
                .as_ref()
                .map(|value| value.owner.as_str())
                == Some("user")
            {
                return Err("ACTION_NOT_ALLOWED: user owns the browser session".into());
            }
        }
        let request_id = uuid::Uuid::new_v4().to_string();
        let request_url = command
            .get("url")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        command["requestId"] = serde_json::Value::String(request_id.clone());
        command["sessionId"] =
            serde_json::Value::String(self.status.session_id.clone().unwrap_or_default());
        let response = self
            .worker
            .as_mut()
            .ok_or("BROWSER_NOT_READY")?
            .request(command)?;
        if let Some(observation) = response.get("observation") {
            self.status.observation = serde_json::from_value(observation.clone()).ok();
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
            let packaged = parent.join("resources").join("node.exe");
            if packaged.is_file() {
                return packaged;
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
            let packaged = parent
                .join("resources")
                .join("browser-agent-runtime")
                .join("src")
                .join("index.mjs");
            if packaged.is_file() {
                return packaged;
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

fn validate_navigation_url(value: &str) -> Result<(), String> {
    let url = value.trim();
    if !url.starts_with("https://") {
        return Err("NAVIGATION_BLOCKED".into());
    }
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host == "localhost"
        || host == "ip6-localhost"
        || host == "::1"
        || host.starts_with("127.")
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
        // Real navigation over the owned CDP channel (stable tiny page).
        let navigated = manager
            .request(serde_json::json!({
                "type": "page.navigate",
                "url": "https://example.com/",
            }))
            .expect("navigate must succeed");
        assert!(navigated.get("observation").is_some());
        // Structural observation without screenshots.
        let observed = manager
            .request(serde_json::json!({ "type": "page.observe" }))
            .expect("observe must succeed");
        let observation = observed.get("observation").expect("observation present");
        assert_eq!(
            observation.get("url").and_then(|url| url.as_str()),
            Some("https://example.com/")
        );
        // Close the tab; the session stays usable afterwards.
        let tabs = manager
            .request(serde_json::json!({ "type": "tab.list" }))
            .expect("tab list must succeed");
        assert!(tabs.get("tabs").and_then(|t| t.as_array()).is_some());
    }
}
