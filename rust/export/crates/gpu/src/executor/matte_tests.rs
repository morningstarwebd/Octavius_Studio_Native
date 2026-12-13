//! GPU mask-matte integration: a supplied matte frame must change the rendered
//! result, and a missing frame under the default policy must fail the pass.

use std::collections::HashMap;
use std::sync::Arc;

use ner_mask_intel::{
    InMemoryMatteProvider, MatteFormat, MatteFrame, MatteInput, MediaTime, MissingMattePolicy,
};

use super::*;

fn at_ms(ms: i64) -> MediaTime {
    MediaTime::new(ms * 1000, 1, 1_000_000).unwrap()
}

fn matte_input(pts_us: i64, missing: MissingMattePolicy) -> MatteInput {
    MatteInput {
        asset_id: "asset".to_string(),
        set_id: "split".to_string(),
        pts: MediaTime::new(pts_us, 1, 1_000_000).unwrap(),
        time_domain: Default::default(),
        width: 2,
        height: 1,
        format: MatteFormat::R8Unorm,
        alpha: Default::default(),
        missing,
    }
}

async fn setup() -> Option<RenderGraphExecutor> {
    let dev = match GpuDevice::new().await.expect("GpuDevice::new panicked") {
        Some(d) => d,
        None => {
            eprintln!("SKIP mask matte tests: no GPU adapter available");
            return None;
        }
    };
    Some(RenderGraphExecutor::new(dev))
}

fn opaque_source(exec: &RenderGraphExecutor, w: u32, h: u32) -> Arc<wgpu::Texture> {
    let tex = Arc::new(exec.create_render_target(w, h, "matte_src").0);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for p in rgba.chunks_mut(4) {
        p[0] = 255;
        p[3] = 255;
    }
    exec.write_texture_aligned(&tex, &rgba, w, h, "matte_src");
    tex
}

#[tokio::test]
async fn matte_frame_drives_mask_coverage() {
    let Some(mut exec) = setup().await else {
        return;
    };
    let mut provider = InMemoryMatteProvider::new();
    provider.insert(
        "split",
        MatteFrame::from_r8(2, 1, at_ms(0), vec![255, 0], 1.0).unwrap(),
    );
    exec.set_matte_provider(Some(Arc::new(provider)));

    let (w, h) = (8u32, 2u32);
    let src = opaque_source(&exec, w, h);
    let mut prev = HashMap::new();
    prev.insert("src".to_string(), src);

    let masks = vec![MaskParams {
        matte: Some(matte_input(0, MissingMattePolicy::Fail)),
        combine: ner_mask_intel::CombineMode::Lighten,
        ..Default::default()
    }];
    let out = exec
        .render_mask("m", &Port::new("src"), &masks, false, &prev, w, h)
        .expect("matte mask pass");
    let pixels = exec.readback_texture(&out, w, h, 0).expect("readback");

    let left = pixels[(0 * w as usize) * 4 + 3];
    let right = pixels[(0 * w as usize + 7) * 4 + 3];
    assert!(left > 200, "left half should be covered, got alpha {left}");
    assert!(
        right < 40,
        "right half should be masked out, got alpha {right}"
    );
}

#[tokio::test]
async fn missing_matte_frame_fails_the_pass() {
    let Some(mut exec) = setup().await else {
        return;
    };
    exec.set_matte_provider(Some(Arc::new(InMemoryMatteProvider::new())));

    let (w, h) = (8u32, 2u32);
    let src = opaque_source(&exec, w, h);
    let mut prev = HashMap::new();
    prev.insert("src".to_string(), src);

    let masks = vec![MaskParams {
        matte: Some(matte_input(250_000, MissingMattePolicy::Fail)),
        ..Default::default()
    }];
    assert!(
        exec.render_mask("m", &Port::new("src"), &masks, false, &prev, w, h)
            .is_err(),
        "a missing matte frame under the fail policy must error"
    );
}

#[tokio::test]
async fn transparent_missing_policy_renders_zero_coverage() {
    let Some(mut exec) = setup().await else {
        return;
    };
    exec.set_matte_provider(Some(Arc::new(InMemoryMatteProvider::new())));

    let (w, h) = (8u32, 2u32);
    let src = opaque_source(&exec, w, h);
    let mut prev = HashMap::new();
    prev.insert("src".to_string(), src);

    let masks = vec![MaskParams {
        matte: Some(matte_input(250_000, MissingMattePolicy::Transparent)),
        ..Default::default()
    }];
    let out = exec
        .render_mask("m", &Port::new("src"), &masks, false, &prev, w, h)
        .expect("explicit transparent policy");
    let pixels = exec.readback_texture(&out, w, h, 0).expect("readback");
    assert!(pixels.chunks(4).all(|p| p[3] == 0), "coverage must be 0");
}
