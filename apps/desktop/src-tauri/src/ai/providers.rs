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
    ProviderPreset {
        id: "opencode",
        base_url: "https://opencode.ai/zen/v1",
    },
    ProviderPreset {
        id: "openrouter",
        base_url: "https://openrouter.ai/api/v1",
    },
    ProviderPreset {
        id: "openai",
        base_url: "https://api.openai.com/v1",
    },
    ProviderPreset {
        id: "ollama",
        base_url: "http://localhost:11434/v1",
    },
    ProviderPreset {
        id: "anthropic",
        base_url: "https://api.anthropic.com/v1",
    },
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

/// GATE 7: provider capability matrix. Only `stream_usage` is ENFORCED today
/// (the gateway omits `stream_options.include_usage` where unsupported);
/// the rest describe current gateway behavior for telemetry and future
/// gates. `stream_usage` defaults to false: usage tracking is optional,
/// provider compatibility is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub stream_usage: bool,
    pub tool_calling: bool,
    pub structured_output: bool,
}

pub fn capabilities_for(provider_id: &str) -> ProviderCapabilities {
    match provider_id.trim() {
        "openai" | "openrouter" | "opencode" => ProviderCapabilities {
            streaming: true,
            stream_usage: true,
            tool_calling: true,
            structured_output: false,
        },
        _ => ProviderCapabilities {
            streaming: true,
            stream_usage: false,
            tool_calling: true,
            structured_output: false,
        },
    }
}

fn join(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

/// Compare base URLs by SHAPE, not by bytes. The old check was an exact string
/// compare, so a trailing slash — or the UI echoing back a base URL it stored
/// earlier — produced a hard `AI_BASE_URL_MISMATCH` for a perfectly valid
/// preset URL. Normalizing keeps the security property (a preset may not be
/// pointed at an arbitrary relay) while tolerating cosmetic differences.
fn normalize_base(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    // Lowercase only the scheme+host so a path segment keeps its case.
    match trimmed.find("://") {
        Some(scheme_end) => {
            let (head, rest) = trimmed.split_at(scheme_end + 3);
            match rest.find('/') {
                Some(host_end) => {
                    format!(
                        "{}{}{}",
                        head,
                        rest[..host_end].to_ascii_lowercase(),
                        &rest[host_end..]
                    )
                }
                None => format!("{}{}", head, rest.to_ascii_lowercase()),
            }
        }
        None => trimmed.to_ascii_lowercase(),
    }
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
        if normalize_base(base) != normalize_base(preset.base_url) {
            return Err(format!(
                "AI_BASE_URL_MISMATCH: {} expects {}, but {base} was requested.",
                preset.id, preset.base_url
            ));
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
        assert_eq!(
            endpoint.chat_url,
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(endpoint.models_url, "https://api.openai.com/v1/models");
    }

    #[test]
    fn preset_override_must_match_exactly() {
        assert!(resolve_endpoint("openai", Some("https://api.openai.com/v1")).is_ok());
        assert!(resolve_endpoint("openai", Some("https://evil.test/v1")).is_err());
    }

    #[test]
    fn preset_override_tolerates_cosmetic_differences() {
        // A trailing slash or a re-cased host is the SAME endpoint; rejecting it
        // produced "AI_BASE_URL_MISMATCH" for a valid preset URL.
        assert!(resolve_endpoint("openai", Some("https://api.openai.com/v1/")).is_ok());
        assert!(resolve_endpoint("openai", Some("https://API.OpenAI.com/v1")).is_ok());
        assert!(resolve_endpoint("openai", Some("  https://api.openai.com/v1  ")).is_ok());
        // …but a different host or path is still refused.
        assert!(resolve_endpoint("openai", Some("https://api.openai.com/v2")).is_err());
        assert!(resolve_endpoint("openai", Some("https://evil.test/v1")).is_err());
        let err = resolve_endpoint("openai", Some("https://evil.test/v1")).unwrap_err();
        assert!(
            err.contains("api.openai.com"),
            "the error should say which URL was expected: {err}"
        );
    }

    #[test]
    fn custom_requires_safe_url() {
        assert!(resolve_endpoint("custom", Some("https://my.proxy/v1")).is_ok());
        assert!(resolve_endpoint("custom", Some("http://10.0.0.5/v1")).is_err());
        assert!(resolve_endpoint("custom", None).is_err());
        assert!(resolve_endpoint("nope", None).is_err());
    }

    #[test]
    fn stream_usage_is_capability_gated_with_safe_default() {
        // Verified OpenAI-compatible chat surfaces may receive
        // `stream_options.include_usage`; everything else (and unknown ids)
        // must omit it — usage tracking is optional, compatibility is not.
        for provider in ["openai", "openrouter", "opencode"] {
            assert!(
                capabilities_for(provider).stream_usage,
                "{provider} should support stream usage"
            );
        }
        for provider in ["ollama", "anthropic", "google", "custom", "nope"] {
            assert!(
                !capabilities_for(provider).stream_usage,
                "{provider} must NOT receive stream_options"
            );
        }
    }

    #[test]
    fn capability_matrix_covers_all_presets() {
        for preset in PRESETS {
            let caps = capabilities_for(preset.id);
            assert!(caps.streaming, "{} must stream", preset.id);
        }
    }
}
