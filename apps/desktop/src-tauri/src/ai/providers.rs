//! Provider table + OpenAI-compatible request shaping.
//!
//! Source of truth mirrors `apps/editor-ui/.../ai/types.ts PROVIDER_PRESETS`:
//! every preset speaks `POST {base}/chat/completions` and (optionally)
//! `GET {base}/models`. Custom endpoints are allowed but must be https (or
//! loopback) — enforced in [`resolve_endpoint`].

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct ProviderPreset {
    pub id: &'static str,
    pub base_url: &'static str,
}

pub const PRESETS: &[ProviderPreset] = &[
    ProviderPreset { id: "opencode", base_url: "https://opencode.ai/zen/v1" },
    ProviderPreset { id: "openrouter", base_url: "https://openrouter.ai/api/v1" },
    ProviderPreset { id: "openai", base_url: "https://api.openai.com/v1" },
    ProviderPreset { id: "ollama", base_url: "http://localhost:11434/v1" },
    ProviderPreset { id: "anthropic", base_url: "https://api.anthropic.com/v1" },
    ProviderPreset {
        id: "google",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedEndpoint {
    pub provider_id: String,
    pub chat_url: String,
    pub models_url: String,
}

fn join(base: &str, path: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'))
}

/// Resolve `(provider_id, base_url_override)` to concrete URLs.
///
/// Rules: known presets must use their exact default base URL (prevents an
/// open relay); `custom` accepts any override passing
/// [`crate::ai::security::validate_provider_url`]; empty override falls back
/// to the preset default.
pub fn resolve_endpoint(
    provider_id: &str,
    base_url_override: Option<&str>,
) -> Result<ResolvedEndpoint, String> {
    let provider_id = provider_id.trim();
    if provider_id.is_empty() {
        return Err("AI_PROVIDER_REQUIRED".into());
    }
    if provider_id == "custom" {
        let base = base_url_override.unwrap_or_default().trim();
        if base.is_empty() {
            return Err("AI_BASE_URL_REQUIRED".into());
        }
        crate::ai::security::validate_provider_url(base)?;
        return Ok(ResolvedEndpoint {
            provider_id: provider_id.to_owned(),
            chat_url: join(base, "chat/completions"),
            models_url: join(base, "models"),
        });
    }
    let preset = PRESETS
        .iter()
        .find(|preset| preset.id == provider_id)
        .ok_or_else(|| "AI_PROVIDER_UNKNOWN".to_string())?;
    if let Some(base) = base_url_override.map(str::trim).filter(|s| !s.is_empty()) {
        if base != preset.base_url {
            return Err("AI_BASE_URL_MISMATCH".into());
        }
    }
    Ok(ResolvedEndpoint {
        provider_id: provider_id.to_owned(),
        chat_url: join(preset.base_url, "chat/completions"),
        models_url: join(preset.base_url, "models"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_presets_resolve_to_fixed_urls() {
        let endpoint = resolve_endpoint("openai", None).unwrap();
        assert_eq!(endpoint.chat_url, "https://api.openai.com/v1/chat/completions");
        assert_eq!(endpoint.models_url, "https://api.openai.com/v1/models");
    }

    #[test]
    fn preset_override_must_match_exactly() {
        assert!(resolve_endpoint("openai", Some("https://api.openai.com/v1")).is_ok());
        assert!(resolve_endpoint("openai", Some("https://evil.test/v1")).is_err());
    }

    #[test]
    fn custom_requires_safe_url() {
        assert!(resolve_endpoint("custom", Some("https://my.proxy/v1")).is_ok());
        assert!(resolve_endpoint("custom", Some("http://10.0.0.5/v1")).is_err());
        assert!(resolve_endpoint("custom", None).is_err());
        assert!(resolve_endpoint("nope", None).is_err());
    }
}
