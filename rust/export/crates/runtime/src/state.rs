use ner_protocol::capabilities::Capability;
use ner_protocol::messages::RuntimeStatus;
use std::sync::Arc;

/// RuntimeState is the single source of truth for runtime state.
///
/// All status and capability queries go through this struct.
/// Capabilities are derived from runtime state and are never set independently.
pub struct RuntimeState {
    status: RuntimeStatus,
    has_gpu: bool,
    instance_id: String,
}

impl RuntimeState {
    pub fn new(instance_id: String) -> Self {
        Self {
            status: RuntimeStatus::WarmingUp,
            has_gpu: false,
            instance_id,
        }
    }

    pub fn status(&self) -> RuntimeStatus {
        self.status.clone()
    }

    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    pub fn set_status(&mut self, status: RuntimeStatus) {
        self.status = status;
    }

    pub fn set_has_gpu(&mut self, has_gpu: bool) {
        self.has_gpu = has_gpu;
    }

    /// Derive capabilities from current runtime state.
    /// Capabilities are NEVER set independently — always derived from status.
    pub fn capabilities(&self) -> Vec<Capability> {
        match &self.status {
            RuntimeStatus::Ready => {
                let mut caps = vec![
                    Capability::ExportSubmit,
                    Capability::ExportCancel,
                    Capability::ConnectorPackageSubmit,
                    Capability::ConnectorBakeSubmit,
                ];
                if !self.has_gpu {
                    caps.push(Capability::CpuRender);
                } else {
                    caps.push(Capability::AlphaRender);
                }
                caps
            }
            RuntimeStatus::Degraded { .. } => {
                // Degraded = software path only. Do NOT advertise GPU/alpha
                // capabilities here; degrade honestly to CPU render.
                vec![
                    Capability::ExportSubmit,
                    Capability::ExportCancel,
                    Capability::CpuRender,
                    Capability::ConnectorPackageSubmit,
                    Capability::ConnectorBakeSubmit,
                ]
            }
            RuntimeStatus::WarmingUp | RuntimeStatus::Busy | RuntimeStatus::Unavailable { .. } => {
                // No export capabilities
                vec![]
            }
        }
    }

    /// Check if the runtime can accept export jobs.
    pub fn can_export(&self) -> bool {
        matches!(
            self.status,
            RuntimeStatus::Ready | RuntimeStatus::Degraded { .. }
        )
    }
}

/// Shared runtime state wrapped in Arc for safe concurrent access.
pub type SharedRuntimeState = Arc<parking_lot::RwLock<RuntimeState>>;
