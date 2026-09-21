use serde::{Deserialize, Serialize};

use crate::capabilities::Capability;

pub const PROTOCOL_VERSION: &str = "1.0";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandshakeRequest {
    pub protocol_version: String,
    pub client_id: String,
    pub editor_version: String,
    pub schema_versions: Vec<u32>,
    pub latest_schema_version: u32,
    pub required_capabilities: Vec<Capability>,
    pub preferred_capabilities: Vec<Capability>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandshakeResponse {
    pub protocol_version: String,
    pub runtime_version: String,
    pub status: HandshakeStatus,
    pub supported_schema_versions: Vec<u32>,
    pub preferred_schema_version: u32,
    pub supported_capabilities: Vec<Capability>,
    pub unsupported_capabilities: Vec<Capability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_required: Option<Vec<Capability>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandshakeStatus {
    Ok,
    ProtocolMismatch,
    CapabilityMismatch,
    SchemaUnsupported,
}
