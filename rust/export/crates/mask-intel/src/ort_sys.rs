//! Safe, typed Rust abstractions over ONNX Runtime via `ort` (`load-dynamic`)
//! with DirectML GPU acceleration and CPU fallback.

use std::path::Path;
use std::sync::Arc;

use ort::{DirectMLExecutionProvider, Session};

use crate::error::{MaskError, MaskResult};
use crate::ort_probe::{probe_onnxruntime, OrtLibraryInfo};

pub(crate) fn map_ort_err(e: ort::Error) -> MaskError {
    MaskError::InvalidMatte(format!("ONNX Runtime error: {e}"))
}

/// Shared runtime context ensuring the probed ONNX Runtime shared library is
/// initialized once for `ort` before creating sessions.
pub struct OrtContext {
    pub info: OrtLibraryInfo,
}

impl OrtContext {
    pub fn load() -> MaskResult<Arc<Self>> {
        let info = probe_onnxruntime()?;
        ort::init_from(info.path.to_string_lossy().as_ref())
            .commit()
            .map_err(map_ort_err)?;
        Ok(Arc::new(Self { info }))
    }

    pub fn create_session(
        self: &Arc<Self>,
        model_path: &Path,
        prefer_gpu: bool,
    ) -> MaskResult<(NativeOrtSession, bool)> {
        if prefer_gpu && self.info.directml_supported {
            if let Ok(builder) = Session::builder() {
                if let Ok(builder) = builder.with_intra_threads(4) {
                    if let Ok(builder) = builder
                        .with_execution_providers([DirectMLExecutionProvider::default()
                            .with_device_id(0)
                            .build()])
                    {
                        if let Ok(session) = builder.commit_from_file(model_path) {
                            return Ok((NativeOrtSession { session }, true));
                        }
                    }
                }
            }
        }

        let session = Session::builder()
            .map_err(map_ort_err)?
            .with_intra_threads(4)
            .map_err(map_ort_err)?
            .commit_from_file(model_path)
            .map_err(map_ort_err)?;

        Ok((NativeOrtSession { session }, false))
    }
}

/// Safe RAII wrapper around `ort::session::Session`.
pub struct NativeOrtSession {
    pub session: Session,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ort_context_initializes_from_probed_windows_runtime() {
        if probe_onnxruntime().is_err() {
            // Skip cleanly on hosts without onnxruntime.dll.
            return;
        }
        let ctx = OrtContext::load().expect("ort::init_from must succeed on probed runtime");
        assert!(!ctx.info.version.is_empty());

        // Verify missing model path returns a typed MaskError rather than crashing/panicking.
        let missing = Path::new("nonexistent_sam2_model.onnx");
        let err = ctx
            .create_session(missing, false)
            .err()
            .expect("missing model must return Err");
        assert!(matches!(err, MaskError::InvalidMatte(_)));
    }

    #[test]
    fn ort_session_and_inference_smoke_test_with_probed_runtime() {
        if probe_onnxruntime().is_err() {
            return;
        }
        let _ctx = OrtContext::load().expect("ort::init_from must succeed");
        // Minimal valid ONNX ModelProto (ir_version=7, opset=13, Identity: x[2] -> y[2]).
        const TINY_IDENTITY_ONNX: &[u8] = &[
            0x08, 0x07, // ir_version = 7
            0x3A, 0x37, // graph (55 bytes)
            0x0A, 0x10, 0x0A, 0x01, b'x', 0x12, 0x01, b'y', 0x22, 0x08, b'I', b'd', b'e', b'n',
            b't', b'i', b't', b'y', // node: Identity(x -> y)
            0x12, 0x01, b'g', // graph.name = "g"
            0x5A, 0x0F, 0x0A, 0x01, b'x', 0x12, 0x0A, 0x0A, 0x08, 0x08, 0x01, 0x12, 0x04, 0x0A,
            0x02, 0x08, 0x02, // input x: float[2]
            0x62, 0x0F, 0x0A, 0x01, b'y', 0x12, 0x0A, 0x0A, 0x08, 0x08, 0x01, 0x12, 0x04, 0x0A,
            0x02, 0x08, 0x02, // output y: float[2]
            0x42, 0x02, 0x10, 0x0D, // opset_import: version 13
        ];

        let session = Session::builder()
            .expect("session builder")
            .with_intra_threads(1)
            .expect("intra threads")
            .commit_from_memory(TINY_IDENTITY_ONNX)
            .expect("commit tiny Identity ONNX model from memory");

        let input = ort::Tensor::from_array(([2usize], vec![1.25f32, -3.5f32])).unwrap();
        let outputs = session.run(ort::inputs!["x" => input].unwrap()).unwrap();
        let (_, y) = outputs["y"].try_extract_raw_tensor::<f32>().unwrap();
        assert_eq!(y, &[1.25f32, -3.5f32]);
    }
}
