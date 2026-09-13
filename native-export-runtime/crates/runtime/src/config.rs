pub const PROTOCOL_VERSION: &str = "1.0";
pub const DEFAULT_PORT: u16 = 9876;
pub const DEFAULT_IDLE_TIMEOUT: u64 = 300; // 5 minutes

/// Load allowed origins from runtime.toml configuration
pub fn load_allowed_origins() -> Vec<String> {
    // Default to localhost origins for v1 (LocalTrusted mode)
    let mut origins = vec![
        "http://localhost:3000".to_string(),
        "http://127.0.0.1:3000".to_string(),
        "http://localhost:5173".to_string(),
        "http://127.0.0.1:5173".to_string(),
    ];

    // Try to load from runtime.toml if it exists
    if let Ok(config) = std::fs::read_to_string("runtime.toml") {
        if let Ok(parsed) = toml::from_str::<RuntimeConfig>(&config) {
            if !parsed.allowed_origins.is_empty() {
                origins = parsed.allowed_origins;
            }
        }
    }

    origins
}

#[derive(serde::Deserialize)]
struct RuntimeConfig {
    #[serde(default)]
    allowed_origins: Vec<String>,
}
