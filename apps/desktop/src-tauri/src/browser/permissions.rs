use super::runtime::{AuthorizationBinding, BrowserRuntimeManager};

pub fn create_authorization(
    manager: &mut BrowserRuntimeManager,
    action_type: &str,
    target_id: &str,
) -> Result<String, String> {
    manager.authorize(action_type, target_id)
}

pub fn is_expired(binding: &AuthorizationBinding, now_ms: u64) -> bool {
    binding.used || binding.expires_at_ms <= now_ms
}
