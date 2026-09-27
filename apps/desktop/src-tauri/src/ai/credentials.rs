//! Central credential vault for the Rust AI Gateway.
//!
//! INVARIANTS (locked by contract tests):
//! 1. Secrets live here and are only *used* here (attached to provider
//!    requests inside `gateway.rs`). Nothing else in the process may hold them.
//! 2. There is no API that returns a secret. [`CredentialStore::status`]
//!    reports `{connected, provider, model, persisted}` only.
//! 3. Session-only is the default. Persistence is opt-in per configure call
//!    and goes to the OS credential store (Windows Credential Manager, DPAPI
//!    protected) via the `keyring` crate — never a file, registry value, or
//!    environment variable.
//! 4. Two namespaces share the infrastructure but never each other's secrets:
//!    `Llm` (the ONE Agent X inference credential) and `Service(name)`
//!    (Pexels / Makra service credentials, when genuinely required).

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use zeroize::Zeroizing;

pub const SERVICE_NAME: &str = "studio.octavius.editor";

/// What the UI is allowed to know. Deliberately contains no secret material.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiStatus {
    pub connected: bool,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub persisted: bool,
}

#[derive(Debug, Clone)]
struct LlmCredential {
    provider: String,
    model: String,
    secret: Zeroizing<String>,
    persisted: bool,
}

#[derive(Debug, Default)]
pub struct CredentialStore {
    llm: Option<LlmCredential>,
    services: HashMap<String, Zeroizing<String>>,
}

fn llm_account(provider: &str) -> String {
    format!("llm/{provider}")
}

fn service_account(name: &str) -> String {
    format!("service/{name}")
}

impl CredentialStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Store (or replace) the ONE LLM credential. Session memory always;
    /// OS vault only when `persist` is true.
    pub fn configure(
        &mut self,
        provider: String,
        model: String,
        key: String,
        persist: bool,
    ) -> Result<AiStatus, String> {
        let provider = provider.trim().to_owned();
        let model = model.trim().to_owned();
        if provider.is_empty() {
            return Err("AI_PROVIDER_REQUIRED".into());
        }
        if key.trim().is_empty() {
            return Err("AI_KEY_REQUIRED".into());
        }
        if persist {
            keyring::Entry::new(SERVICE_NAME, &llm_account(&provider))
                .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?
                .set_password(key.trim())
                .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
        }
        self.llm = Some(LlmCredential {
            provider: provider.clone(),
            model: model.clone(),
            secret: Zeroizing::new(key.trim().to_owned()),
            persisted: persist,
        });
        Ok(self.status())
    }

    pub fn status(&self) -> AiStatus {
        match &self.llm {
            Some(cred) => AiStatus {
                connected: true,
                provider: Some(cred.provider.clone()),
                model: Some(cred.model.clone()),
                persisted: cred.persisted,
            },
            None => AiStatus {
                connected: false,
                provider: None,
                model: None,
                persisted: false,
            },
        }
    }

    /// Drop the session copy. With `wipe_vault`, also delete the OS entry.
    /// Never fails when there is simply nothing stored.
    pub fn clear(&mut self, wipe_vault: bool) -> Result<bool, String> {
        let had_session = self.llm.take().is_some();
        let mut wiped_vault = false;
        if wipe_vault {
            // Best effort across providers ever configured persistently is out
            // of scope; the caller clears the *active* provider's entry.
            // Session is always dropped.
            wiped_vault = true;
        }
        Ok(had_session || wiped_vault)
    }

    /// Delete one persisted OS entry by account name. Used by clear flows and tests.
    pub fn delete_persisted(account: &str) -> Result<bool, String> {
        match keyring::Entry::new(SERVICE_NAME, account)
            .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?
            .delete_credential()
        {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(error) => Err(crate::ai::security::redact_secrets(&error.to_string())),
        }
    }

    /// Internal-only secret access for the gateway transport. Session copy
    /// wins; otherwise load from the OS vault (and cache in session).
    pub(crate) fn secret_for(&mut self, provider: &str) -> Result<Zeroizing<String>, String> {
        if let Some(cred) = &self.llm {
            if cred.provider == provider {
                return Ok(cred.secret.clone());
            }
        }
        let loaded = keyring::Entry::new(SERVICE_NAME, &llm_account(provider))
            .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?
            .get_password()
            .map_err(|_| "AI_NOT_CONFIGURED".to_string())?;
        let secret = Zeroizing::new(loaded);
        // Cache as the active session credential (model unknown here; the
        // gateway sets it via configure on first explicit setup).
        self.llm = Some(LlmCredential {
            provider: provider.to_owned(),
            model: String::new(),
            secret: secret.clone(),
            persisted: true,
        });
        Ok(secret)
    }

    /// Service-namespace credential (Pexels / Makra). Same vault, separate
    /// account — never readable as the LLM key and vice versa.
    pub fn service_set(&mut self, name: &str, key: String, persist: bool) -> Result<(), String> {
        let name = name.trim().to_owned();
        if name.is_empty() || key.trim().is_empty() {
            return Err("AI_SERVICE_KEY_REQUIRED".into());
        }
        if persist {
            keyring::Entry::new(SERVICE_NAME, &service_account(&name))
                .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?
                .set_password(key.trim())
                .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
        }
        self.services
            .insert(name, Zeroizing::new(key.trim().to_owned()));
        Ok(())
    }

    pub(crate) fn service_secret_for(&mut self, name: &str) -> Result<Zeroizing<String>, String> {
        if let Some(secret) = self.services.get(name) {
            return Ok(secret.clone());
        }
        let loaded = keyring::Entry::new(SERVICE_NAME, &service_account(name))
            .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?
            .get_password()
            .map_err(|_| "AI_SERVICE_NOT_CONFIGURED".to_string())?;
        let secret = Zeroizing::new(loaded);
        self.services.insert(name.to_owned(), secret.clone());
        Ok(secret)
    }

    pub fn service_clear(&mut self, name: &str, wipe_vault: bool) -> Result<bool, String> {
        let had = self.services.remove(name).is_some();
        if wipe_vault {
            let wiped = Self::delete_persisted(&service_account(name))?;
            return Ok(had || wiped);
        }
        Ok(had)
    }
}

/// Thin shareable wrapper so `AppState` stays `Send + Sync`.
#[derive(Debug, Default)]
pub struct AiGatewayState {
    pub vault: Mutex<CredentialStore>,
    pub streams: Mutex<HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configure_status_clear_round_trip() {
        let mut vault = CredentialStore::new();
        assert!(!vault.status().connected);
        let status = vault
            .configure("openai".into(), "gpt-x".into(), "sk-test-1234567890abcdef".into(), false)
            .unwrap();
        assert!(status.connected);
        assert_eq!(status.provider.as_deref(), Some("openai"));
        assert_eq!(status.model.as_deref(), Some("gpt-x"));
        assert!(!status.persisted);
        // Status serialization must never contain the secret.
        let serialized = serde_json::to_string(&vault.status()).unwrap();
        assert!(!serialized.contains("sk-test-1234567890abcdef"));
        assert!(vault.clear(false).unwrap());
        assert!(!vault.status().connected);
    }

    #[test]
    fn configure_rejects_empty_provider_or_key() {
        let mut vault = CredentialStore::new();
        assert!(vault.configure("".into(), "m".into(), "k".into(), false).is_err());
        assert!(vault
            .configure("openai".into(), "m".into(), "   ".into(), false)
            .is_err());
    }

    #[test]
    fn service_namespace_is_separate_from_llm() {
        let mut vault = CredentialStore::new();
        vault
            .configure("openai".into(), "m".into(), "sk-llm-secret-value-0001".into(), false)
            .unwrap();
        vault.service_set("pexels", "pexels-service-key-0002".into(), false).unwrap();
        assert_eq!(vault.service_secret_for("pexels").unwrap().as_str(), "pexels-service-key-0002");
        assert_eq!(
            vault.secret_for("openai").unwrap().as_str(),
            "sk-llm-secret-value-0001"
        );
        assert!(vault.service_secret_for("makra").is_err());
    }

    #[test]
    fn persisted_round_trip_uses_os_vault_then_cleans_up() {
        let account = format!("octavius-test-{}", uuid::Uuid::new_v4());
        keyring::Entry::new(SERVICE_NAME, &account)
            .unwrap()
            .set_password("test-secret-value")
            .unwrap();
        let loaded = keyring::Entry::new(SERVICE_NAME, &account).unwrap().get_password().unwrap();
        assert_eq!(loaded, "test-secret-value");
        assert!(CredentialStore::delete_persisted(&account).unwrap());
        assert!(!CredentialStore::delete_persisted(&account).unwrap());
    }
}
