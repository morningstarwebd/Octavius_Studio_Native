use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

pub fn extract(url: &str, schema: serde_json::Value) -> Result<serde_json::Value, String> {
    if !url.starts_with("https://") {
        return Err("EXTRACTION_URL_BLOCKED".into());
    }
    let script = if let Some(path) = std::env::var_os("OCTAVIUS_MAKRA_RUNTIME_DIR") {
        std::path::PathBuf::from(path).join("src").join("index.mjs")
    } else if let Ok(exe) = std::env::current_exe() {
        let packaged = exe.parent().map(|parent| {
            parent
                .join("resources")
                .join("makra")
                .join("src")
                .join("index.mjs")
        });
        packaged.filter(|path| path.is_file()).unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("..")
                .join("services")
                .join("makra")
                .join("src")
                .join("index.mjs")
        })
    } else {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("services")
            .join("makra")
            .join("src")
            .join("index.mjs")
    };
    let work_dir = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Octavius")
        .join("makra-worker");
    std::fs::create_dir_all(&work_dir)
        .map_err(|error| format!("EXTRACTION_UNAVAILABLE: {error}"))?;
    let mut child = Command::new(crate::browser::runtime::node_executable())
        .arg(&script)
        .current_dir(&work_dir)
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
        .env(
            "MAKRA_API_KEY",
            std::env::var("MAKRA_API_KEY").unwrap_or_default(),
        )
        .env(
            "MAKRA_BASE_URL",
            std::env::var("MAKRA_BASE_URL").unwrap_or_else(|_| "https://api.makralabs.org".into()),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("EXTRACTION_UNAVAILABLE: {error}"))?;
    let mut input = child.stdin.take().ok_or("EXTRACTION_UNAVAILABLE")?;
    let request = serde_json::json!({ "type": "extract", "requestId": uuid::Uuid::new_v4().to_string(), "url": url, "schema": schema });
    input
        .write_all(
            serde_json::to_string(&request)
                .map_err(|error| error.to_string())?
                .as_bytes(),
        )
        .map_err(|error| error.to_string())?;
    input.write_all(b"\n").map_err(|error| error.to_string())?;
    input.flush().map_err(|error| error.to_string())?;
    let stdout = child.stdout.take().ok_or("EXTRACTION_UNAVAILABLE")?;
    let mut reader = BufReader::new(stdout);
    let mut response = String::new();
    reader
        .read_line(&mut response)
        .map_err(|error| error.to_string())?;
    let _ = child.kill();
    let _ = child.wait();
    if response.trim().is_empty() {
        return Err("EXTRACTION_UNAVAILABLE".into());
    }
    let value: serde_json::Value = serde_json::from_str(response.trim())
        .map_err(|error| format!("EXTRACTION_UNAVAILABLE: {error}"))?;
    if value.get("type").and_then(|value| value.as_str()) == Some("operation.error") {
        return Err(value
            .get("message")
            .and_then(|value| value.as_str())
            .unwrap_or("EXTRACTION_UNAVAILABLE")
            .into());
    }
    Ok(value.get("result").cloned().unwrap_or(value))
}
