use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionIdentity {
    pub session_id: String,
    pub surface_id: String,
    pub browser_instance_id: String,
    pub profile_id: String,
}

pub fn same_session(left: &SessionIdentity, right: &SessionIdentity) -> bool {
    left.session_id == right.session_id
        && left.surface_id == right.surface_id
        && left.browser_instance_id == right.browser_instance_id
        && left.profile_id == right.profile_id
}
