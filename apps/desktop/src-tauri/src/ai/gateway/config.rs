use std::sync::atomic::Ordering;
use crate::ai::credentials::{AiGatewayState, AiStatus};
use crate::ai::providers::resolve_endpoint;
use super::types::ConnectionTest;

/// directly and are never registered themselves.
pub fn octavius_ai_status(gateway: &AiGatewayState) -> AiStatus {
    gateway.vault.lock().status()
}

pub fn octavius_ai_configure(
    gateway: &AiGatewayState,
    provider_id: String,
    model: String,
    api_key: String,
    persist: bool,
) -> Result<AiStatus, String> {
    // Provider must be known before a secret is accepted.
    resolve_endpoint(&provider_id, None)?;
    gateway
        .vault
        .lock()
        .configure(provider_id, model, api_key, persist)
}

/// P0-C: promote an already-stored provider credential into the active
/// session slot (provider switch without retyping the key). Unknown
/// providers are rejected before the vault is consulted; a known provider
/// with no stored credential yields `AI_PROVIDER_CREDENTIAL_REQUIRED`.
pub fn octavius_ai_activate_provider(
    gateway: &AiGatewayState,
    provider_id: String,
    model: String,
) -> Result<AiStatus, String> {
    // Provider must be known before activation is attempted.
    resolve_endpoint(&provider_id, None)?;
    gateway
        .vault
        .lock()
        .activate_provider(provider_id, model)
}

pub fn octavius_ai_clear(gateway: &AiGatewayState, wipe_vault: bool) -> Result<bool, String> {
    // Best-effort OS-entry cleanup for the active provider.
    let provider = gateway.vault.lock().status().provider;
    let session_cleared = gateway.vault.lock().clear(false)?;
    if wipe_vault {
        if let Some(provider) = provider {
            let account = format!("llm/{provider}");
            let _ = crate::ai::credentials::CredentialStore::delete_persisted(&account);
        }
        // A wipe removes the boot-restore marker too, or `status()` would
        // keep reporting a credential that no longer exists.
        let _ = crate::ai::credentials::CredentialStore::delete_persisted(
            crate::ai::credentials::LLM_ACTIVE_META,
        );
        return Ok(true);
    }
    Ok(session_cleared)
}


pub fn octavius_ai_cancel(gateway: &AiGatewayState, stream_id: String) -> Result<bool, String> {
    if stream_id.trim().is_empty() {
        return Ok(false);
    }
    match gateway.streams.lock().get(&stream_id) {
        Some(flag) => {
            flag.store(true, Ordering::Relaxed);
            Ok(true)
        }
        // Stream hasn't registered yet (invoke still queued): park the cancel
        // so stream start consumes it instead of losing it. Prune stale
        // entries so unknown ids can't grow the map.
        None => {
            let now = std::time::Instant::now();
            let mut pending = gateway.pending_cancels.lock();
            pending.retain(|_, at| now.duration_since(*at) < crate::ai::credentials::PENDING_CANCEL_TTL);
            pending.insert(stream_id, now);
            // `true`: the cancellation is recorded and WILL take effect —
            // callers must not treat "stream unknown yet" as "cancel lost".
            Ok(true)
        }
    }
}
