use std::path::PathBuf;

pub struct BootstrapConfig {
    pub install_dir: PathBuf,
    pub runtime_binary: PathBuf,
    pub service_json: PathBuf,
}

impl BootstrapConfig {
    pub fn detect() -> Self {
        let base = match std::env::consts::OS {
            "windows" => dirs::data_local_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Trimora")
                .join("runtime"),
            "macos" => dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Library")
                .join("Application Support")
                .join("Trimora")
                .join("runtime"),
            _ => dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".local")
                .join("share")
                .join("trimora")
                .join("runtime"),
        };

        let runtime_binary = if cfg!(target_os = "windows") {
            base.join("trimora-runtime.exe")
        } else {
            base.join("trimora-runtime")
        };

        Self {
            install_dir: base.clone(),
            runtime_binary,
            service_json: base.join("service.json"),
        }
    }

    pub fn release_url(&self) -> String {
        let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "x86_64") => "windows-x86_64",
            ("macos", "aarch64") => "macos-aarch64",
            ("macos", "x86_64") => "macos-x86_64",
            ("linux", "x86_64") => "linux-x86_64",
            _ => panic!("Unsupported platform"),
        };
        format!(
            "https://github.com/trimora/runtime/releases/latest/download/trimora-runtime-{}.zip",
            platform
        )
    }
}

#[derive(serde::Serialize, serde::Deserialize, Debug)]
pub struct ServiceInfo {
    pub version: u32,
    pub pid: u32,
    pub port: u16,
    pub host: String,
    pub runtime_version: String,
    pub protocol_version: String,
    pub started_at: String,
}
