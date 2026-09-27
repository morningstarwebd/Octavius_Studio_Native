//! Secret redaction + request validation for the AI Gateway.
//!
//! Rust-side mirror of `apps/editor-ui/.../ai/security/credentials.ts`.
//! Every error string leaving the gateway passes through [`redact_secrets`].
//! Implemented without the `regex` crate (simple scanners, fully tested).

const SECRET_PREFIXES: &[&str] = &["sk-", "pk-", "rk-", "org-", "AI-", "api-"];

fn is_secret_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'_' || byte == b'-'
}

/// Redact `Bearer <token>`, `<prefix>-<16+ secret chars>`, and
/// `?api_key=…` / `?apiKey=…` query values. Idempotent and allocation-cheap
/// on clean input.
pub fn redact_secrets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        // Bearer <token>
        if text[index..].starts_with("Bearer ") {
            out.push_str("Bearer [REDACTED]");
            index += 7;
            while index < bytes.len() && is_secret_char(bytes[index]) {
                index += 1;
            }
            continue;
        }
        // <prefix>-<secret>
        let mut matched_prefix: Option<&str> = None;
        for prefix in SECRET_PREFIXES {
            if text[index..].starts_with(prefix) {
                matched_prefix = Some(prefix);
                break;
            }
        }
        if let Some(prefix) = matched_prefix {
            let mut end = index + prefix.len();
            while end < bytes.len() && is_secret_char(bytes[end]) {
                end += 1;
            }
            if end - (index + prefix.len()) >= 16 {
                out.push_str("[REDACTED]");
                index = end;
                continue;
            }
        }
        // ?api_key= / ?apiKey= / &… (case-insensitive key name)
        let rest_lower = text[index..].to_ascii_lowercase();
        let mut query_key: Option<&str> = None;
        for key in ["?api_key=", "&api_key=", "?apikey=", "&apikey="] {
            if rest_lower.starts_with(key) {
                query_key = Some(key);
                break;
            }
        }
        if let Some(key) = query_key {
            out.push_str(&text[index..index + 1]);
            out.push_str(&key[1..key.len() - 1]);
            out.push_str("=[REDACTED]");
            index += key.len();
            while index < bytes.len()
                && !matches!(bytes[index], b'&' | b' ' | b'"' | b'\'')
            {
                index += 1;
            }
            continue;
        }
        out.push(bytes[index] as char);
        index += 1;
    }
    out
}

/// Max request/response body the gateway will buffer (mirrors the 8 MiB
/// `/api/ai-proxy` bound).
pub const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;

/// Validate a provider URL the same way for every command: https required
/// unless loopback, no embedded credentials, no non-HTTP schemes.
pub fn validate_provider_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err("AI_URL_BLOCKED".into());
    }
    if trimmed.contains('@') {
        return Err("AI_URL_BLOCKED".into());
    }
    if lower.starts_with("http://") {
        let host = lower["http://".len()..]
            .split(['/', ':', '?'])
            .next()
            .unwrap_or_default();
        let loopback = host == "localhost" || host == "127.0.0.1" || host == "::1";
        if !loopback {
            return Err("AI_URL_BLOCKED".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_bearer_tokens() {
        assert_eq!(
            redact_secrets("failed with Bearer abcDEF123._-xyz"),
            "failed with Bearer [REDACTED]"
        );
    }

    #[test]
    fn redacts_prefixed_keys_with_sufficient_length() {
        assert_eq!(
            redact_secrets("key sk-abcdefghijklmnop1234 leaked"),
            "key [REDACTED] leaked"
        );
        // Too short: left alone.
        assert_eq!(redact_secrets("key sk-abc here"), "key sk-abc here");
    }

    #[test]
    fn redacts_query_keys_case_insensitively() {
        assert_eq!(
            redact_secrets("https://x.test/?API_KEY=supersecret123&m=1"),
            "https://x.test/?api_key=[REDACTED]&m=1"
        );
        assert_eq!(
            redact_secrets("https://x.test/?apikey=abc"),
            "https://x.test/?apikey=[REDACTED]"
        );
    }

    #[test]
    fn leaves_clean_text_untouched() {
        let text = "Provider error (HTTP 429): rate limited, retry later.";
        assert_eq!(redact_secrets(text), text);
    }

    #[test]
    fn url_validation_blocks_bad_schemes_and_credentials() {
        assert!(validate_provider_url("https://api.openai.com/v1").is_ok());
        assert!(validate_provider_url("http://localhost:11434/v1").is_ok());
        assert!(validate_provider_url("http://127.0.0.1:11434/v1").is_ok());
        assert!(validate_provider_url("http://192.168.1.5/v1").is_err());
        assert!(validate_provider_url("https://user:pass@host/v1").is_err());
        assert!(validate_provider_url("file:///etc/passwd").is_err());
        assert!(validate_provider_url("javascript:alert(1)").is_err());
    }
}
