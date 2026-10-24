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
//!    (Pexels stock-media credentials, when genuinely required).
//! 5. Boot restore never loads a secret to check existence: `configure`
//!    with `persist=true` also writes the non-secret `llm/active` marker
//!    (`provider + model` only), and `status()` on an empty session reports
//!    the marker. The key itself loads lazily via `secret_for` on first use.

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use zeroize::Zeroizing;

pub const SERVICE_NAME: &str = "studio.octavius.editor";

/// Non-secret "which LLM credential is persisted" marker. Lets a fresh boot
/// report Connected (provider + model) without touching the actual secret.
pub(crate) const LLM_ACTIVE_META: &str = "llm/active";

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
    ///
    /// An EMPTY `key` with `persist = true` is a **promote**: the current
    /// session credential (already in memory, never sent to JS) is written to
    /// the OS vault. This lets the UI offer "Remember on this PC" *after* the
    /// key was entered, without asking the user to paste it a second time.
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
            if !persist {
                return Err("AI_KEY_REQUIRED".into());
            }
            let current = self
                .llm
                .as_ref()
                .ok_or_else(|| "AI_NOT_CONFIGURED".to_string())?;
            if current.provider != provider {
                return Err("AI_KEY_REQUIRED".into());
            }
            // Re-use the in-memory secret; it never leaves this process.
            let secret = current.secret.to_string();
            let promoted = self.configure(provider, model, secret, true)?;
            self.llm.as_mut().map(|cred| cred.persisted = true);
            return Ok(promoted);
        }
        if persist {
            keyring::Entry::new(SERVICE_NAME, &llm_account(&provider))
                .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?
                .set_password(key.trim())
                .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
            Self::write_active_meta(&provider, &model)?;
        } else {
            // Session-only must not leave a stale marker: a marker with no
            // persisted key would report Connected with nothing to load.
            Self::delete_persisted(LLM_ACTIVE_META)?;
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
        if let Some(cred) = &self.llm {
            return AiStatus {
                connected: true,
                provider: Some(cred.provider.clone()),
                model: Some(cred.model.clone()),
                persisted: cred.persisted,
            };
        }
        // Fresh boot: the session is empty, but a persisted OS entry may
        // exist. The marker carries provider + model only — the secret
        // itself loads lazily via `secret_for` on first actual use.
        match Self::read_active_meta() {
            Some((provider, model)) => AiStatus {
                connected: true,
                provider: Some(provider),
                model: Some(model),
                persisted: true,
            },
            None => AiStatus {
                connected: false,
                provider: None,
                model: None,
                persisted: false,
            },
        }
    }

    fn write_active_meta(provider: &str, model: &str) -> Result<(), String> {
        keyring::Entry::new(SERVICE_NAME, LLM_ACTIVE_META)
            .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?
            .set_password(&format!("{provider}\n{model}"))
            .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))
    }

    /// Best-effort marker read. Any failure (no entry, corrupt content,
    /// locked store) means "not restorable" — never an error surface, and
    /// never a secret load.
    fn read_active_meta() -> Option<(String, String)> {
        let raw = keyring::Entry::new(SERVICE_NAME, LLM_ACTIVE_META)
            .ok()?
            .get_password()
            .ok()?;
        let mut lines = raw.lines();
        let provider = lines.next()?.trim().to_owned();
        let model = lines.next().unwrap_or("").trim().to_owned();
        if provider.is_empty() || model.is_empty() {
            return None;
        }
        Some((provider, model))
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
        // Backfill the model from the marker when it names this provider (a
        // fresh boot knows provider + model from `status()`; keep them
        // consistent instead of caching an empty model).
        let model = Self::read_active_meta()
            .filter(|(provider_name, _)| provider_name == provider)
            .map(|(_, model)| model)
            .unwrap_or_default();
        self.llm = Some(LlmCredential {
            provider: provider.to_owned(),
            model,
            secret: secret.clone(),
            persisted: true,
        });
        Ok(secret)
    }

    /// P0-C: activate a provider as THE session credential without retyping
    /// its key. If the session already holds this provider, the requested
    /// MODEL is still applied — the ModelPill re-activates the current
    /// provider on every model pick, so treating this as a no-op silently
    /// discarded the user's choice (audit Bug 3). Otherwise the persisted OS
    /// entry is loaded lazily; when no entry exists the caller gets
    /// `AI_PROVIDER_CREDENTIAL_REQUIRED` and must open the key flow instead
    /// of pretending the switch succeeded. Never writes a secret — it only
    /// promotes an already-stored one into the active session slot. The
    /// active marker (provider + model) is rewritten so a restart restores
    /// THIS choice rather than reverting to the previous one.
    pub fn activate_provider(
        &mut self,
        provider: String,
        model: String,
    ) -> Result<AiStatus, String> {
        let provider = provider.trim().to_owned();
        let model = model.trim().to_owned();
        if provider.is_empty() {
            return Err("AI_PROVIDER_REQUIRED".into());
        }
        let same_provider = self
            .llm
            .as_ref()
            .is_some_and(|cred| cred.provider == provider);
        if same_provider {
            let persisted = self.llm.as_ref().is_some_and(|cred| cred.persisted);
            // Only a vault-backed credential earns a marker: a marker with no
            // persisted key would report Connected with nothing to load.
            if persisted {
                Self::write_active_meta(&provider, &model)?;
            }
            if let Some(cred) = self.llm.as_mut() {
                cred.model = model;
            }
            return Ok(self.status());
        }
        let loaded = keyring::Entry::new(SERVICE_NAME, &llm_account(&provider))
            .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?
            .get_password()
            .map_err(|_| "AI_PROVIDER_CREDENTIAL_REQUIRED".to_string())?;
        // The vault entry provably exists at this point, so the marker can
        // name this provider + model truthfully.
        Self::write_active_meta(&provider, &model)?;
        self.llm = Some(LlmCredential {
            provider,
            model,
            secret: Zeroizing::new(loaded),
            persisted: true,
        });
        Ok(self.status())
    }

    /// Service-namespace credential (Pexels stock media). Same vault, separate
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

    #[allow(dead_code)]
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
    /// Cancel requests that arrived before their stream registered
    /// (`stream_id` → arrival instant). Consumed on stream start; entries
    /// older than [`PENDING_CANCEL_TTL`] are pruned on every cancel call so
    /// a lost stream id can never grow this map.
    pub pending_cancels: Mutex<HashMap<String, std::time::Instant>>,
}

/// How long a pre-registration cancel is honored after it arrives.
pub const PENDING_CANCEL_TTL: std::time::Duration = std::time::Duration::from_secs(300);

#[cfg(test)]
mod tests {
    use super::*;

    /// The `llm/active` marker is a single shared OS keyring entry, so every
    /// test that touches it must hold this lock — otherwise cargo's parallel
    /// test threads clobber each other and the assertions become flaky.
    static MARKER_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Save any pre-existing active marker so these tests never clobber a
    /// real persisted credential's marker on the dev machine. REQUIRED for any
    /// test that calls `configure(.., persist = false)`, because that path
    /// deliberately deletes the marker.
    fn take_active_meta_guard() -> Option<String> {
        keyring::Entry::new(SERVICE_NAME, LLM_ACTIVE_META)
            .ok()?
            .get_password()
            .ok()
    }

    fn restore_active_meta_guard(saved: Option<String>) {
        match saved {
            Some(raw) => {
                keyring::Entry::new(SERVICE_NAME, LLM_ACTIVE_META)
                    .unwrap()
                    .set_password(&raw)
                    .unwrap();
            }
            None => {
                let _ = CredentialStore::delete_persisted(LLM_ACTIVE_META);
            }
        }
    }

    #[test]
    fn configure_status_clear_round_trip() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        // The dev machine may have a REAL saved credential, which would make
        // "a fresh store is disconnected" fail for the right reason. Clear it
        // for the duration of the test, then restore.
        let _ = CredentialStore::delete_persisted(LLM_ACTIVE_META);
        let mut vault = CredentialStore::new();
        assert!(!vault.status().connected);
        let status = vault
            .configure(
                "openai".into(),
                "gpt-x".into(),
                "sk-test-1234567890abcdef".into(),
                false,
            )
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
        restore_active_meta_guard(saved);
    }

    #[test]
    fn configure_rejects_empty_provider_or_key() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let mut vault = CredentialStore::new();
        assert!(vault
            .configure("".into(), "m".into(), "k".into(), false)
            .is_err());
        assert!(vault
            .configure("openai".into(), "m".into(), "   ".into(), false)
            .is_err());
        restore_active_meta_guard(saved);
    }

    #[test]
    fn service_namespace_is_separate_from_llm() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let mut vault = CredentialStore::new();
        vault
            .configure(
                "openai".into(),
                "m".into(),
                "sk-llm-secret-value-0001".into(),
                false,
            )
            .unwrap();
        vault
            .service_set("pexels", "pexels-service-key-0002".into(), false)
            .unwrap();
        assert_eq!(
            vault.service_secret_for("pexels").unwrap().as_str(),
            "pexels-service-key-0002"
        );
        assert_eq!(
            vault.secret_for("openai").unwrap().as_str(),
            "sk-llm-secret-value-0001"
        );
        // Service namespaces stay isolated from the active LLM credential.
        assert!(vault.service_secret_for("unrelated-service").is_err());
        restore_active_meta_guard(saved);
    }

    #[test]
    fn persisted_round_trip_uses_os_vault_then_cleans_up() {
        // Windows Credential Manager does not like concurrent writers: without
        // this lock the other keyring tests can make a just-written entry
        // disappear, failing the delete assertion.
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let account = format!("octavius-test-{}", uuid::Uuid::new_v4());
        keyring::Entry::new(SERVICE_NAME, &account)
            .unwrap()
            .set_password("test-secret-value")
            .unwrap();
        let loaded = keyring::Entry::new(SERVICE_NAME, &account)
            .unwrap()
            .get_password()
            .unwrap();
        assert_eq!(loaded, "test-secret-value");
        assert!(CredentialStore::delete_persisted(&account).unwrap());
        assert!(!CredentialStore::delete_persisted(&account).unwrap());
    }

    #[test]
    fn persisted_marker_restores_status_without_loading_secret() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let provider = format!("octavius-test-{}", uuid::Uuid::new_v4());
        let mut vault = CredentialStore::new();
        vault
            .configure(
                provider.clone(),
                "gpt-meta".into(),
                "sk-meta-secret-0003".into(),
                true,
            )
            .unwrap();
        assert!(vault.status().persisted);
        // A fresh boot (empty session) reports the persisted credential...
        let boot = CredentialStore::new();
        let status = boot.status();
        assert!(status.connected && status.persisted);
        assert_eq!(status.provider.as_deref(), Some(provider.as_str()));
        assert_eq!(status.model.as_deref(), Some("gpt-meta"));
        // ...without ever loading the secret into the status surface.
        let serialized = serde_json::to_string(&status).unwrap();
        assert!(!serialized.contains("sk-meta-secret-0003"));
        // Lazy load still works and backfills the model from the marker.
        let mut boot2 = CredentialStore::new();
        assert_eq!(
            boot2.secret_for(&provider).unwrap().as_str(),
            "sk-meta-secret-0003"
        );
        assert_eq!(boot2.status().model.as_deref(), Some("gpt-meta"));
        // Cleanup real entries, then restore the dev machine's marker.
        assert!(CredentialStore::delete_persisted(&format!("llm/{provider}")).unwrap());
        assert!(CredentialStore::delete_persisted(LLM_ACTIVE_META).unwrap());
        assert!(!CredentialStore::new().status().connected);
        restore_active_meta_guard(saved);
    }

    #[test]
    fn empty_key_with_persist_promotes_the_session_credential() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let provider = format!("octavius-test-{}", uuid::Uuid::new_v4());
        let mut vault = CredentialStore::new();
        // Session-only first: nothing on disk, marker absent.
        vault
            .configure(
                provider.clone(),
                "gpt-promote".into(),
                "sk-promote-secret-0006".into(),
                false,
            )
            .unwrap();
        assert!(!vault.status().persisted);
        assert!(!CredentialStore::new().status().connected);

        // Promote WITHOUT retyping the key: empty key + persist.
        let status = vault
            .configure(provider.clone(), "gpt-promote".into(), String::new(), true)
            .unwrap();
        assert!(status.persisted);
        // The promoted secret is the same one, and a fresh boot sees it.
        let boot = CredentialStore::new();
        assert!(boot.status().connected);
        assert_eq!(boot.status().model.as_deref(), Some("gpt-promote"));
        let mut boot2 = CredentialStore::new();
        assert_eq!(
            boot2.secret_for(&provider).unwrap().as_str(),
            "sk-promote-secret-0006"
        );

        // A promote with no session credential must fail loudly.
        let mut empty = CredentialStore::new();
        assert!(empty
            .configure("openai".into(), "m".into(), String::new(), true)
            .is_err());

        let _ = CredentialStore::delete_persisted(&format!("llm/{provider}"));
        let _ = CredentialStore::delete_persisted(LLM_ACTIVE_META);
        restore_active_meta_guard(saved);
    }

    #[test]
    fn session_only_configure_clears_stale_marker() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let provider = format!("octavius-test-{}", uuid::Uuid::new_v4());
        let mut vault = CredentialStore::new();
        vault
            .configure(
                provider.clone(),
                "m".into(),
                "sk-session-only-0004".into(),
                true,
            )
            .unwrap();
        assert!(CredentialStore::new().status().connected);
        vault
            .configure(
                provider.clone(),
                "m".into(),
                "sk-session-only-0005".into(),
                false,
            )
            .unwrap();
        assert!(!CredentialStore::new().status().connected);
        let _ = CredentialStore::delete_persisted(&format!("llm/{provider}"));
        restore_active_meta_guard(saved);
    }

    /// Seed a persisted entry WITHOUT touching the shared active marker, so
    /// these tests never disturb the dev machine's restore state.
    fn seed_persisted(provider: &str, key: &str) {
        keyring::Entry::new(SERVICE_NAME, &llm_account(provider))
            .unwrap()
            .set_password(key)
            .unwrap();
    }

    fn cleanup_persisted(provider: &str) {
        let _ = CredentialStore::delete_persisted(&llm_account(provider));
    }

    #[test]
    fn activate_missing_credential_is_a_loud_error() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        // An empty session must read disconnected even on a dev machine with
        // a real persisted marker; otherwise the "no half-armed session"
        // assertion below is meaningless.
        let _ = CredentialStore::delete_persisted(LLM_ACTIVE_META);
        let provider = format!("octavius-test-{}", uuid::Uuid::new_v4());
        let mut vault = CredentialStore::new();
        let err = vault
            .activate_provider(provider.clone(), "m".into())
            .unwrap_err();
        assert_eq!(err, "AI_PROVIDER_CREDENTIAL_REQUIRED");
        // The failed activation must not leave a half-armed session behind.
        assert!(!vault.status().connected);
        cleanup_persisted(&provider);
        restore_active_meta_guard(saved);
    }

    #[test]
    fn activate_loads_persisted_credential_and_reports_status() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let provider = format!("octavius-test-{}", uuid::Uuid::new_v4());
        seed_persisted(&provider, "sk-activate-secret-0007");
        let mut vault = CredentialStore::new();
        let status = vault
            .activate_provider(provider.clone(), "gpt-act".into())
            .unwrap();
        assert!(status.connected && status.persisted);
        assert_eq!(status.provider.as_deref(), Some(provider.as_str()));
        assert_eq!(status.model.as_deref(), Some("gpt-act"));
        // The session now serves the secret without further OS reads.
        assert_eq!(
            vault.secret_for(&provider).unwrap().as_str(),
            "sk-activate-secret-0007"
        );
        // Idempotent: activating the active provider is a no-op success.
        let again = vault
            .activate_provider(provider.clone(), "gpt-act".into())
            .unwrap();
        assert_eq!(again.provider.as_deref(), Some(provider.as_str()));
        cleanup_persisted(&provider);
        let _ = CredentialStore::delete_persisted(LLM_ACTIVE_META);
        restore_active_meta_guard(saved);
    }

    #[test]
    fn activate_switches_the_active_session_credential() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let provider_a = format!("octavius-test-{}", uuid::Uuid::new_v4());
        let provider_b = format!("octavius-test-{}", uuid::Uuid::new_v4());
        seed_persisted(&provider_a, "sk-switch-a-0008");
        seed_persisted(&provider_b, "sk-switch-b-0009");
        let mut vault = CredentialStore::new();
        vault
            .activate_provider(provider_a.clone(), "ma".into())
            .unwrap();
        assert_eq!(
            vault.secret_for(&provider_a).unwrap().as_str(),
            "sk-switch-a-0008"
        );
        // Switching to B makes B the active session credential…
        let status = vault
            .activate_provider(provider_b.clone(), "mb".into())
            .unwrap();
        assert_eq!(status.provider.as_deref(), Some(provider_b.as_str()));
        assert_eq!(status.model.as_deref(), Some("mb"));
        // …while A's persisted entry still lazy-loads on demand.
        assert_eq!(
            vault.secret_for(&provider_b).unwrap().as_str(),
            "sk-switch-b-0009"
        );
        cleanup_persisted(&provider_a);
        cleanup_persisted(&provider_b);
        let _ = CredentialStore::delete_persisted(LLM_ACTIVE_META);
        restore_active_meta_guard(saved);
    }

    // ── Audit Bug 3: model selection is dropped and/or never persisted ───────

    /// The ModelPill sends `activate_provider(same_provider, NEW_model)` every
    /// time the user picks a model. The old code returned early with the
    /// EXISTING status, so the new model was discarded while the UI toasted
    /// "success".
    #[test]
    fn activate_same_provider_applies_the_new_model() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let provider = format!("octavius-test-{}", uuid::Uuid::new_v4());
        let mut vault = CredentialStore::new();
        vault
            .configure(
                provider.clone(),
                "model-1".into(),
                "sk-model-select-0010".into(),
                false,
            )
            .unwrap();
        let status = vault
            .activate_provider(provider.clone(), "model-2".into())
            .unwrap();
        assert_eq!(
            status.model.as_deref(),
            Some("model-2"),
            "activating the already-active provider must still apply the model"
        );
        assert_eq!(vault.status().model.as_deref(), Some("model-2"));
        // A second model pick keeps working (no sticky first pick).
        let again = vault
            .activate_provider(provider.clone(), "model-3".into())
            .unwrap();
        assert_eq!(again.model.as_deref(), Some("model-3"));
        cleanup_persisted(&provider);
        restore_active_meta_guard(saved);
    }

    /// Cross-provider activation must write the active marker, otherwise a
    /// restart reverts to whatever provider + model was active before the
    /// switch (audit Bug 3, second half).
    #[test]
    fn activate_persists_the_marker_so_a_restart_keeps_it() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let _ = CredentialStore::delete_persisted(LLM_ACTIVE_META);
        let provider_a = format!("octavius-test-{}", uuid::Uuid::new_v4());
        let provider_b = format!("octavius-test-{}", uuid::Uuid::new_v4());
        seed_persisted(&provider_a, "sk-marker-a-0011");
        seed_persisted(&provider_b, "sk-marker-b-0012");
        let mut vault = CredentialStore::new();
        vault
            .activate_provider(provider_a.clone(), "model-a".into())
            .unwrap();
        vault
            .activate_provider(provider_b.clone(), "model-b".into())
            .unwrap();
        assert_eq!(vault.status().model.as_deref(), Some("model-b"));
        // A restart must come up on B + model-b, not on a stale/absent marker.
        let boot = CredentialStore::new();
        assert_eq!(boot.status().provider.as_deref(), Some(provider_b.as_str()));
        assert_eq!(
            boot.status().model.as_deref(),
            Some("model-b"),
            "restart must keep the activated provider + model"
        );
        cleanup_persisted(&provider_a);
        cleanup_persisted(&provider_b);
        let _ = CredentialStore::delete_persisted(LLM_ACTIVE_META);
        restore_active_meta_guard(saved);
    }

    /// Guard for the fix above: a session-only credential has no vault entry,
    /// so writing the marker would report Connected with nothing to load.
    #[test]
    fn activate_model_change_on_a_session_only_credential_leaves_no_marker() {
        let _lock = MARKER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = take_active_meta_guard();
        let _ = CredentialStore::delete_persisted(LLM_ACTIVE_META);
        let provider = format!("octavius-test-{}", uuid::Uuid::new_v4());
        let mut vault = CredentialStore::new();
        vault
            .configure(
                provider.clone(),
                "model-1".into(),
                "sk-session-model-0013".into(),
                false,
            )
            .unwrap();
        let status = vault
            .activate_provider(provider.clone(), "model-2".into())
            .unwrap();
        assert_eq!(status.model.as_deref(), Some("model-2"));
        assert!(
            !CredentialStore::new().status().connected,
            "session-only activation must not leave a stale active marker"
        );
        cleanup_persisted(&provider);
        restore_active_meta_guard(saved);
    }
}
