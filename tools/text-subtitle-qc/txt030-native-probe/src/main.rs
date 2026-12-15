//! TXT-030 native-render qualification probe (harness only, no renderer changes).
//!
//! Builds TXT-029-identical fixtures (F1 migrated canonical caption;
//! typography/effects grid; F1+softFocus preset shape) as engine `Project`s
//! and renders them through the native preview path
//! (`octavius_playback::scene::render_monitor`, 480x270) at defined
//! timestamps. Writes raw RGBA + a JSON manifest (checksums, ink counts) to
//! the output dir given as argv[1]. Pixel assertions happen in Python on the
//! preserved artifacts (TXT-014/TXT-029 method).
//!
//! Recorded condition difference vs the TXT-029 browser leg: font face is the
//! engine default (browser leg used Inter-Bold/Inter via CSS). All effect /
//! typography values, timestamps and fixture text are identical.

use std::collections::HashMap;
use std::path::PathBuf;

use octavius_core::model::{
    create_empty_project, Clip, ClipType, Project, TimeRange, Track, TrackGroup, TrackType,
};
use octavius_core::text;
use octavius_playback::scene::{render_monitor, MONITOR_H, MONITOR_W};
use serde_json::{json, Value};

fn project_with_text(clip_id: &str, details: Value) -> Project {
    let mut p = create_empty_project("txt030-text");
    p.tracks.insert(
        "t1".to_string(),
        Track {
            id: "t1".to_string(),
            track_type: TrackType::Text,
            group: TrackGroup::Text,
            name: "T1".to_string(),
            order: 2,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec![clip_id.to_string()],
            paired_track_id: None,
            format: None,
            solo: false,
            applied_effects: vec![],
        },
    );
    p.clips.insert(
        clip_id.to_string(),
        Clip {
            id: clip_id.to_string(),
            clip_type: ClipType::Text,
            track_id: "t1".to_string(),
            asset_id: None,
            name: "Text".to_string(),
            display: TimeRange { from: 0.0, to: 5000.0 },
            trim: TimeRange { from: 0.0, to: 5000.0 },
            transform: Default::default(),
            details,
            applied_effects: Vec::new(),
            effect_ids: Vec::new(),
            keyframe_ids: Vec::new(),
            metadata: None,
            link_group_id: None,
            is_rotoscope_subject: false,
            rotoscope_source_track_id: None,
            rotoscope_matte_set_id: None,
            rotoscope_matte_version: None,
            rotoscope_matte_quality: None,
            label: None,
            is_merged: false,
            merged_clip_data: None,
            source_fps: None,
            source_duration: None,
            insertion_in: None,
            insertion_out: None,
        },
    );
    p
}

fn project_with_caption(clip_id: &str, text_str: &str, from_ms: f64, to_ms: f64) -> Project {
    let mut p = create_empty_project("txt030-caption");
    let track = text::create_caption_track(&p);
    p.tracks.insert(track.id.clone(), track.clone());
    let clip = text::make_caption_clip(clip_id, &track, text_str, from_ms, to_ms);
    p.clips.insert(clip.id.clone(), clip);
    p
}

fn checksum(rgba: &[u8]) -> u64 {
    rgba.iter()
        .fold(0u64, |acc, b| acc.wrapping_mul(31).wrapping_add(*b as u64))
}

fn ink_count(rgba: &[u8]) -> usize {
    rgba.chunks_exact(4)
        .filter(|px| px[3] > 40 && (px[0] > 40 || px[1] > 40 || px[2] > 40))
        .count()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().unwrap_or_else(|| "txt030-native-out".to_string()));
    let (canvas_w, canvas_h) = match args.next() {
        Some(s) => {
            let mut it = s.split('x');
            (
                it.next().unwrap().parse().unwrap(),
                it.next().unwrap().parse().unwrap(),
            )
        }
        None => (MONITOR_W, MONITOR_H),
    };
    std::fs::create_dir_all(&out).unwrap();
    let mut frames: Vec<Value> = Vec::new();

    let render = |frames: &mut Vec<Value>, label: &str, p: &Project, times: &[f64]| {
        for &t in times {
            match render_monitor(p, t, canvas_w, canvas_h) {
                Ok(frame) => {
                    let name = format!("{label}-t{}.rgba", t as i64);
                    std::fs::write(out.join(&name), &frame.rgba).unwrap();
                    frames.push(json!({
                        "label": label, "file": name, "timeMs": t,
                        "width": frame.rgba.len() / 4 / canvas_h as usize,
                        "checksum": checksum(&frame.rgba),
                        "inkPx": ink_count(&frame.rgba),
                    }));
                    println!("{name}: ink={}", ink_count(&frame.rgba));
                }
                Err(e) => {
                    frames.push(json!({"label": label, "timeMs": t, "error": e.to_string()}));
                    println!("{label} t={t}: ERROR {e}");
                }
            }
        }
    };

    // Fixture 1: F1 migrated canonical caption (TXT-029 B snapshot values).
    let f1_patch = json!({
        "text": "I",
        "color": "#FFFFFF",
        "fontSize": 32,
        "fontWeight": 700,
        "fontStyle": "normal",
        "wordBehavior": { "mode": "currentWord", "activeWordColor": "#A0D83E",
            "highlightBackground": "#A0D83E", "inactiveWordOpacity": 0.4 },
        "appearedColor": "#FFFFFF",
        "activeColor": "#A0D83E",
        "activeFillColor": "transparent",
        "effects": {
            "glow": { "enabled": true, "layers": [{ "color": "#A0D83E", "blur": 18,
                "intensity": 1, "spread": 0, "opacity": 1 }] },
            "stroke": { "enabled": true, "layers": [{ "color": "#000000",
                "width": 1.92, "opacity": 1 }] }
        },
        "blur": 2,
        "borderWidth": 0,
        "borderColor": "transparent",
        "__effectsMigratedV1": true
    });
    let mut f1 = project_with_caption("cap", "I", 0.0, 5000.0);
    f1.clips.get_mut("cap").unwrap().details =
        text::merge_text_details(&f1.clips["cap"].details, &f1_patch);
    render(&mut frames, "f1-migrated", &f1, &[0.0, 1000.0, 2500.0, 4900.0, 5500.0]);

    // Fixture 2: F1 + preset shape applied in TXT-029 browser leg
    // (animations.in.name=softFocus, animDurationMs=400). B5 native side.
    let mut f1a = f1.clone();
    let anim_patch = json!({
        "animations": { "in": { "name": "softFocus" }, "out": null, "loop": null },
        "animDurationMs": 400
    });
    f1a.clips.get_mut("cap").unwrap().details =
        text::merge_text_details(&f1a.clips["cap"].details, &anim_patch);
    render(&mut frames, "f1-softfocus", &f1a, &[0.0, 100.0, 200.0, 400.0, 1000.0]);

    // Fixture 3: typography/effects grid (TXT-029 E seed values).
    let grid_patch = json!({
        "text": "I",
        "color": "#FF0000",
        "fontSize": 80,
        "fontWeight": 700,
        "fontStyle": "italic",
        "letterSpacing": "2px",
        "effects": {
            "shadow": { "enabled": true, "layers": [{ "x": 2, "y": 3, "blur": 4,
                "color": "#000000", "opacity": 0.5 }] },
            "glow": { "enabled": true, "layers": [{ "color": "#00FF00", "blur": 10,
                "intensity": 1, "spread": 2, "opacity": 0.8 }] },
            "stroke": { "enabled": true, "layers": [
                { "color": "#0000FF", "width": 3, "opacity": 1 },
                { "color": "#FFFF00", "width": 6, "opacity": 1 }] }
        },
        "borderWidth": 0,
        "borderColor": "transparent"
    });
    let mut grid = project_with_text("c", text::default_text_details());
    grid.clips.get_mut("c").unwrap().details =
        text::merge_text_details(&grid.clips["c"].details, &grid_patch);
    render(&mut frames, "typo-grid", &grid, &[1000.0]);

    // TXT-032A discriminating fixture: REVERSED authored order [yellow6, blue3].
    // Paint-order hypothesis predicts BOTH rings visible (yellow outer, blue inner);
    // first-only predicts yellow only; last-only predicts blue only.
    let mut grid_patch_desc = grid_patch.clone();
    grid_patch_desc["effects"]["stroke"]["layers"] = json!([
        { "color": "#FFFF00", "width": 6, "opacity": 1 },
        { "color": "#0000FF", "width": 3, "opacity": 1 }
    ]);
    let mut grid_desc = project_with_text("c", text::default_text_details());
    grid_desc.clips.get_mut("c").unwrap().details =
        text::merge_text_details(&grid_desc.clips["c"].details, &grid_patch_desc);
    render(&mut frames, "typo-grid-desc", &grid_desc, &[1000.0]);

    // TXT-032A IR dump: resolved slot vs IR layers for both grid fixtures.
    for (label, proj) in [("grid-asc", &grid), ("grid-desc", &grid_desc)] {
        let state = octavius_playback::scene::project_to_state(proj);
        for sclip in &state.clips {
            let cid = &sclip.id;
            let ir = ner_evaluation::text_render_ir::build_text_render_ir(sclip);
            println!(
                "IR {label} clip={cid} stroke_layers={:?} stroke_slot={:?}",
                ir.stroke_layers
                    .iter()
                    .map(|s| (s.width, s.color))
                    .collect::<Vec<_>>(),
                ir.stroke
            );
            frames.push(serde_json::json!({
                "label": format!("ir-{label}"), "clipId": cid,
                "strokeLayers": ir.stroke_layers.iter().map(|s| json!({"width": s.width, "color": s.color})).collect::<Vec<_>>(),
                "strokeSlot": ir.stroke,
            }));
        }
    }

    // Control: same caption project, no text clip visible window (empty project).
    let empty = create_empty_project("txt030-empty");
    render(&mut frames, "control-empty", &empty, &[1000.0]);

    let manifest = json!({
        "canvas": [canvas_w, canvas_h],
        "frames": frames,
        "fontNote": "engine default face; browser leg used Inter/Inter-Bold CSS",
    });
    std::fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let _ = HashMap::<String, String>::new();
    println!("manifest written to {}", out.display());
}
