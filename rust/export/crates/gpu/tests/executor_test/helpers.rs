use ner_gpu::GpuDevice;
use ner_render_graph::types::*;

pub(crate) async fn init_gpu() -> Option<GpuDevice> {
    match GpuDevice::new().await {
        Ok(Some(device)) => Some(device),
        Ok(None) => {
            eprintln!("[test] No GPU adapter available — skipping GPU tests");
            None
        }
        Err(e) => {
            eprintln!("[test] GPU init error: {e} — skipping GPU tests");
            None
        }
    }
}

pub(crate) fn solid_graph(color: [f32; 4], w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "solid".into(),
                color,
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("solid"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}

pub(crate) fn copy_graph(w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "solid".into(),
                color: [0.0, 0.5, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Copy {
                node_id: "copy".into(),
                input: Port::new("solid"),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("copy"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}
