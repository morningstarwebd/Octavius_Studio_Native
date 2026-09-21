use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    ExportSubmit,
    ExportCancel,
    ExportPause,
    GpuAcceleration,
    HwEncoding,
    H265Encoding,
    Vp9Encoding,
    CpuRender,
    // ── Connector (standalone link interface) ──────────────────────────
    ConnectorPackageSubmit,
    ConnectorBakeSubmit,
    AlphaRender,
}

impl Capability {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ExportSubmit => "export.submit",
            Self::ExportCancel => "export.cancel",
            Self::ExportPause => "export.pause",
            Self::GpuAcceleration => "gpu_acceleration",
            Self::HwEncoding => "hw_encoding",
            Self::H265Encoding => "h265_encoding",
            Self::Vp9Encoding => "vp9_encoding",
            Self::CpuRender => "cpu_render",
            Self::ConnectorPackageSubmit => "connector.package.submit",
            Self::ConnectorBakeSubmit => "connector.bake.submit",
            Self::AlphaRender => "alpha_render",
        }
    }

    pub fn all_supported() -> Vec<Capability> {
        vec![
            Capability::ExportSubmit,
            Capability::ExportCancel,
            Capability::GpuAcceleration,
            Capability::HwEncoding,
        ]
    }

    pub fn v1_supported() -> Vec<Capability> {
        vec![Capability::ExportSubmit, Capability::ExportCancel]
    }
}
