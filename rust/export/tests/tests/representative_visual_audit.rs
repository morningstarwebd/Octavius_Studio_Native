//! Visual and Parity Verification of Representative Transitions across both panels.

use std::collections::HashMap;
use std::sync::Arc;

use ner_decoder::FrameProvider;
use ner_evaluation::{CancellationToken, EvaluationEngine, FrameContext};
use ner_protocol::snapshot::{
    Background, ExportClip, ExportSnapshot, ExportTrack, ExportTransition, GlobalGrading,
    TimeRange, Transform,
};
use ner_renderer::{Backend, RenderPipeline};
use ner_snapshot::ProjectState;

const W: u32 = 64;
const H: u32 = 64;
const FPS: f64 = 30.0;

const OUT_SRC: &str = "test://audit-out.mp4";
const IN_SRC: &str = "test://audit-in.mp4";

fn default_transform() -> Transform {
    Transform {
        x: 0.0,
        y: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        rotate: 0.0,
        opacity: 1.0,
        flip_x: false,
        flip_y: false,
        anchor_x: 0.5,
        anchor_y: 0.5,
    }
}

fn video_clip(id: &str, src: &str, display: TimeRange, handle: f64) -> ExportClip {
    let mut details = HashMap::new();
    details.insert("src".into(), serde_json::Value::String(src.into()));
    details.insert(
        "color".into(),
        serde_json::Value::String(if id == "out" { "#FF0000" } else { "#0000FF" }.into()),
    );
    let trim_len = display.to - display.from;
    ExportClip {
        id: id.into(),
        clip_type: "video".into(),
        track_id: "track-1".into(),
        name: format!("V {}", id),
        display: display.clone(),
        trim: TimeRange {
            from: handle,
            to: handle + 2.0 * trim_len,
        },
        transform: default_transform(),
        details,
        applied_effects: vec![],
        keyframe_ids: vec![],
        source_fps: None,
        source_duration: None,
        is_merged: Some(false),
        merged_clip_data: None,
    }
}

struct SolidProvider {
    color: [u8; 3],
    width: u32,
    height: u32,
}

impl FrameProvider for SolidProvider {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn get_frame(&self, _time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
        let mut data = Vec::with_capacity((self.width * self.height * 4) as usize);
        for _ in 0..(self.width * self.height) {
            data.extend_from_slice(&[self.color[0], self.color[1], self.color[2], 255]);
        }
        Ok(ner_decoder::VideoFrame {
            width: self.width,
            height: self.height,
            data,
            pts_ms: 0.0,
            synthetic: false,
        })
    }

    fn duration_ms(&self) -> f64 {
        1000.0
    }
}

fn solid_providers() -> HashMap<String, Arc<dyn FrameProvider>> {
    let mut map: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    map.insert(
        OUT_SRC.to_string(),
        Arc::new(SolidProvider {
            color: [255, 0, 0],
            width: W,
            height: H,
        }),
    );
    map.insert(
        IN_SRC.to_string(),
        Arc::new(SolidProvider {
            color: [0, 0, 255],
            width: W,
            height: H,
        }),
    );
    map
}

fn transition_snapshot(kind: &str, params: HashMap<String, f64>, reverse: bool) -> ExportSnapshot {
    let out = video_clip("out", OUT_SRC, TimeRange { from: 0.0, to: 200.0 }, 200.0);
    let inc = video_clip("inc", IN_SRC, TimeRange { from: 200.0, to: 400.0 }, 200.0);
    ExportSnapshot {
        version: ner_protocol::snapshot::SNAPSHOT_VERSION,
        evaluator_version: 1,
        scene_revision: 1,
        id: format!("va-{}", kind),
        name: format!("VA {}", kind),
        fps: FPS,
        width: W,
        height: H,
        duration_ms: 400.0,
        start_frame: 0,
        end_frame: 11,
        total_frames: 12,
        background: Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ExportTrack {
            id: "track-1".into(),
            track_type: "video".into(),
            group: String::new(),
            name: "Video".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec!["out".into(), "inc".into()],
        }],
        clips: vec![out, inc],
        transitions: vec![ExportTransition {
            id: "tr".into(),
            kind: kind.into(),
            outgoing_clip_id: "out".into(),
            incoming_clip_id: Some("inc".into()),
            duration_ms: 160.0,
            alignment: "center".into(),
            easing: "linear".into(),
            params: params.clone(),
            resolved_controls: params,
            family: String::new(),
            shader: String::new(),
            reverse,
            placement: Some("BETWEEN".into()),
        }],
        keyframes_by_clip: HashMap::new(),
        fonts: vec![],
        global_grading: GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    }
}

async fn render_frame(pipe: &mut RenderPipeline, snapshot: &ExportSnapshot, frame_idx: u32) -> Vec<u8> {
    let project = ProjectState::from_snapshot(snapshot.clone()).expect("project");
    let ctx = FrameContext {
        frame_index: frame_idx as u64,
        time_ms: frame_idx as f64 * 1000.0 / FPS,
        fps: FPS,
        width: W,
        height: H,
        cancellation: CancellationToken::new(),
        measurer: None,
    };
    let evaluated = EvaluationEngine::new().evaluate(&project, &ctx);
    let rendered = pipe
        .render_frame(&evaluated, &solid_providers())
        .expect("render_frame");
    rendered.rgba
}

fn avg_color(rgba: &[u8]) -> (f32, f32, f32) {
    let n = rgba.len() / 4;
    let mut r = 0.0;
    let mut g = 0.0;
    let mut b = 0.0;
    for i in (0..rgba.len()).step_by(4) {
        r += rgba[i] as f32;
        g += rgba[i + 1] as f32;
        b += rgba[i + 2] as f32;
    }
    (r / n as f32, g / n as f32, b / n as f32)
}

#[tokio::test]
async fn verify_representative_transitions_visual_behavior() {
    let test_kinds = [
        // Dissolves
        ("cross-dissolve", "Dissolve (Original/Shared)"),
        ("additive-dissolve", "Additive Dissolve (Original)"),
        // Wipes (GPU accelerated)
        ("wipe", "Native Wipe (Original)"),
        ("soft-wipe", "Soft Wipe (Adopted GPU)"),
        ("linear-wipe", "Linear Wipe (Adopted GPU)"),
        ("neon-wipe", "Neon Wipe (Adopted GPU)"),
        // Slide & Push
        ("slide", "Slide (Original)"),
        ("push", "Push (Original)"),
        // Iris & Radial
        ("iris-round", "Iris Round (Original)"),
        ("radial-wipe", "Radial Wipe (Original/Adopted)"),
        // Page Peel
        ("page-peel", "Page Peel (Original)"),
        ("page-turn", "Page Turn (Original)"),
        // Film Impact (Original GPU)
        ("fi-block-motion", "FI Block Motion (Original)"),
        ("fi-burn-chroma", "FI Burn Chroma (Original)"),
        // Adopted CPU-only tier
        ("star-wipe", "Star Wipe (Adopted CPU)"),
        ("panel-wipe", "Panel Wipe (Adopted CPU)"),
        ("stretch-wipe", "Stretch Wipe (Adopted CPU)"),
        ("barn-doors", "Barn Doors (Adopted CPU)"),
        ("luma-fade", "Luma Fade (Adopted CPU)"),
    ];

    let mut pipe_cpu = RenderPipeline::with_backend(W, H, Some(Backend::Cpu)).await;

    println!("\n=== REPRESENTATIVE VISUAL AUDIT (CPU RENDERING / EXPORT PIPELINE) ===");
    for (kind, label) in &test_kinds {
        let snap = transition_snapshot(kind, HashMap::new(), false);

        // Frame 0 (t=0ms, pure Out=Red), Frame 4 (t=133ms, p~0.08), Frame 6 (t=200ms, mid p=0.5), Frame 8 (t=266ms, p~0.92), Frame 11 (t=366ms, pure In=Blue)
        let f0 = render_frame(&mut pipe_cpu, &snap, 0).await;
        let f4 = render_frame(&mut pipe_cpu, &snap, 4).await;
        let f6 = render_frame(&mut pipe_cpu, &snap, 6).await;
        let f8 = render_frame(&mut pipe_cpu, &snap, 8).await;
        let f11 = render_frame(&mut pipe_cpu, &snap, 11).await;

        let c0 = avg_color(&f0);
        let c4 = avg_color(&f4);
        let c6 = avg_color(&f6);
        let c8 = avg_color(&f8);
        let c11 = avg_color(&f11);

        // Assert start is pure Red and end is pure Blue
        assert!(c0.0 > 240.0 && c0.2 < 10.0, "{kind} start frame f0 must be pure Red, got {:?}", c0);
        assert!(c11.2 > 240.0 && c11.0 < 10.0, "{kind} end frame f11 must be pure Blue, got {:?}", c11);

        // Assert midpoint has mixed red and blue or active transition (not pure black)
        let mid_luma = (c6.0 + c6.1 + c6.2) / 3.0;
        assert!(mid_luma > 10.0, "{kind} midpoint f6 must not be black! Got {:?}", c6);

        println!(
            "[{:30}] f0(R):({:.0},{:.0},{:.0}) -> f4:({:.0},{:.0},{:.0}) -> f6(mid):({:.0},{:.0},{:.0}) -> f8:({:.0},{:.0},{:.0}) -> f11(B):({:.0},{:.0},{:.0})",
            label, c0.0, c0.1, c0.2, c4.0, c4.1, c4.2, c6.0, c6.1, c6.2, c8.0, c8.1, c8.2, c11.0, c11.1, c11.2
        );
    }

    println!("\n=== PARAMETER VARIATION & DIRECTION AUDIT ===");
    // Test linear-wipe with angle=90 vs angle=0
    let snap_angle0 = transition_snapshot("linear-wipe", HashMap::from([("angle".into(), 0.0)]), false);
    let snap_angle90 = transition_snapshot("linear-wipe", HashMap::from([("angle".into(), 90.0)]), false);
    let f6_a0 = render_frame(&mut pipe_cpu, &snap_angle0, 6).await;
    let f6_a90 = render_frame(&mut pipe_cpu, &snap_angle90, 6).await;
    // Both should produce non-black blends with different spatial distribution
    assert_ne!(f6_a0, f6_a90, "linear-wipe angle parameter change must affect rendered pixel buffer");
    println!("  [linear-wipe] angle=0 vs angle=90 confirmed visually distinct buffers at mid-frame");

    // Test direction parameter on slide (East=1.0 vs West=3.0)
    let snap_east = transition_snapshot("slide", HashMap::from([("direction".into(), 1.0)]), false);
    let snap_west = transition_snapshot("slide", HashMap::from([("direction".into(), 3.0)]), false);
    let f6_east = render_frame(&mut pipe_cpu, &snap_east, 6).await;
    let f6_west = render_frame(&mut pipe_cpu, &snap_west, 6).await;
    assert_ne!(f6_east, f6_west, "slide direction 1.0 vs 3.0 must produce distinct spatial distribution");
    println!("  [slide] direction=East(1.0) vs West(3.0) confirmed distinct buffers at mid-frame");

    // Test soft-wipe feather parameter
    let snap_sharp = transition_snapshot("soft-wipe", HashMap::from([("feather".into(), 10.0)]), false);
    let snap_soft = transition_snapshot("soft-wipe", HashMap::from([("feather".into(), 500.0)]), false);
    let f6_sharp = render_frame(&mut pipe_cpu, &snap_sharp, 6).await;
    let f6_soft = render_frame(&mut pipe_cpu, &snap_soft, 6).await;
    assert_ne!(f6_sharp, f6_soft, "soft-wipe feather parameter must alter blend profile");
    println!("  [soft-wipe] feather=10.0 vs feather=500.0 confirmed distinct buffers at mid-frame");

    // Test temporal reverse progress inversion (p' = 1 - p) in the export rendering pipeline:
    // At early frame f4: forward is mostly Red (outgoing), reversed is mostly Blue (incoming).
    let snap_fwd = transition_snapshot("cross-dissolve", HashMap::new(), false);
    let snap_rev = transition_snapshot("cross-dissolve", HashMap::new(), true);
    let f4_fwd = render_frame(&mut pipe_cpu, &snap_fwd, 4).await;
    let f4_rev = render_frame(&mut pipe_cpu, &snap_rev, 4).await;
    let c_fwd = avg_color(&f4_fwd);
    let c_rev = avg_color(&f4_rev);
    assert!(c_fwd.0 > 180.0 && c_fwd.2 < 50.0, "fwd f4 must be predominantly Red: {:?}", c_fwd);
    assert!(c_rev.2 > 180.0 && c_rev.0 < 50.0, "rev f4 must be predominantly Blue: {:?}", c_rev);
    println!("  [reverse] temporal progress inversion confirmed at frame 4: fwd=({:.0},{:.0},{:.0}) vs rev=({:.0},{:.0},{:.0})",
        c_fwd.0, c_fwd.1, c_fwd.2, c_rev.0, c_rev.1, c_rev.2);
}
