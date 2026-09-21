use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize)]
pub struct ServiceInfo {
    pub version: u32,
    pub pid: u32,
    pub port: u16,
    pub host: String,
    pub ws_url: String,
    pub started_at: String,
    pub runtime_version: String,
    pub protocol_version: String,
    /// Build identity (git short hash) of THIS binary — distinguishes a stale
    /// runtime from a fresh build at a glance.
    #[serde(default)]
    pub build_id: String,
    /// Absolute path of the running executable — proves which file served.
    #[serde(default)]
    pub exe_path: String,
}

fn service_json_path() -> PathBuf {
    let base = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("native-export-runtime");
    std::fs::create_dir_all(&base).ok();
    base.join("service.json")
}

pub fn write_service_json(port: u16) -> Result<()> {
    let exe_path = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let info = ServiceInfo {
        version: 1,
        pid: std::process::id(),
        port,
        host: "127.0.0.1".to_string(),
        ws_url: format!("ws://127.0.0.1:{}", port),
        started_at: chrono_now(),
        runtime_version: env!("CARGO_PKG_VERSION").to_string(),
        protocol_version: "1.0".to_string(),
        build_id: env!("NER_BUILD_GIT").to_string(),
        exe_path,
    };

    let json = serde_json::to_string_pretty(&info)?;
    std::fs::write(service_json_path(), json)?;
    tracing::info!("Wrote service.json (PID: {})", std::process::id());
    Ok(())
}

pub fn remove_service_json() {
    let path = service_json_path();
    if path.exists() {
        std::fs::remove_file(&path).ok();
        tracing::info!("Removed service.json");
    }
}

pub fn read_service_json() -> Option<ServiceInfo> {
    let path = service_json_path();
    if !path.exists() {
        return None;
    }
    let data = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&data).ok()
}

pub fn stop_running_instance() -> Result<()> {
    if let Some(info) = read_service_json() {
        // Check if PID is alive
        #[cfg(unix)]
        {
            unsafe {
                if libc::kill(info.pid as i32, 0) == 0 {
                    tracing::info!("Stopping runtime with PID {}", info.pid);
                    unsafe {
                        libc::kill(info.pid as i32, libc::SIGTERM);
                    }
                }
            }
        }
        #[cfg(windows)]
        {
            // On Windows, we'll just remove the service.json
            // The runtime will detect it's stale and exit
            tracing::info!("Removing service.json for PID {}", info.pid);
        }
        remove_service_json();
    } else {
        tracing::info!("No running instance found");
    }
    Ok(())
}

fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!(
        "{}-{:02}-{:02}T00:00:00Z",
        1970 + (secs / 31536000) as u32,
        ((secs % 31536000) / 2592000) as u32 + 1,
        ((secs % 2592000) / 86400) as u32 + 1,
    )
}
