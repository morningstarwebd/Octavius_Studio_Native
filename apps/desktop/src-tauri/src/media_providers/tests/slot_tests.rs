use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use octavius_core::model::{
    Clip, ClipType, MediaAsset, Project, Transition, TransitionAlignment, TransitionEasing,
    TransitionHandles, TransitionPlacement,
};
use parking_lot::Mutex;
use crate::media_providers::*;
use super::fixtures::*;


    /// THE PROVIDER MAP, NOT THE KEY GENERATOR.
    ///
    /// The allocator test above proves the SLOTS are right. This proves the
    /// MAP the renderer actually consumes is right: two clips that conflict
    /// must resolve to DIFFERENT provider instances, because a decoder that
    /// keeps a cursor can serve one source position at a time — sharing one
    /// moves each clip along, and the frame that gets published is the WRONG
    /// source timestamp.
    ///
    /// A correct key does not prove this. Only the map does.
    #[test]
    fn conflicting_same_source_clips_resolve_to_independent_providers() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let project = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 2000.0),
            clip_at("b", "video", VIDEO_SRC, 1000.0, 3000.0),
        ]);
        let providers = cache.snapshot(&project);
        assert_eq!(
            cache.failed_count(),
            0,
            "recorded failure: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );

        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        let provider_a = providers
            .get(&key_a)
            .expect("clip a resolves by its own provider key");
        let provider_b = providers
            .get(&key_b)
            .expect("clip b resolves by its own provider key");
        assert!(
            !Arc::ptr_eq(provider_a, provider_b),
            "overlapping clips of one source must not share a decoder cursor"
        );
    }

    /// The inverse: clips that can NEVER be live together may share one
    /// cursor, and sharing is the cheaper, correct choice.
    #[test]
    fn non_overlapping_same_source_clips_share_one_provider() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let project = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 1000.0),
            clip_at("b", "video", VIDEO_SRC, 2000.0, 3000.0),
        ]);
        let providers = cache.snapshot(&project);
        assert_eq!(cache.failed_count(), 0);

        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        let provider_a = providers.get(&key_a).expect("clip a resolves");
        let provider_b = providers.get(&key_b).expect("clip b resolves");
        assert!(
            Arc::ptr_eq(provider_a, provider_b),
            "clips that are never live together may share one cursor"
        );
    }

    /// The dissolve shape: two clips of one source whose display ranges only
    /// TOUCH, joined by a transition. The transition keeps both live across
    /// the overlap window, so they must not share a cursor.
    #[test]
    fn a_transition_pair_resolves_to_independent_providers() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let mut project = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 1000.0),
            clip_at("b", "video", VIDEO_SRC, 1000.0, 2000.0),
        ]);
        project
            .transitions
            .insert("t1".to_string(), transition("a", "b"));
        let providers = cache.snapshot(&project);
        assert_eq!(cache.failed_count(), 0);

        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        let provider_a = providers.get(&key_a).expect("clip a resolves");
        let provider_b = providers.get(&key_b).expect("clip b resolves");
        assert!(
            !Arc::ptr_eq(provider_a, provider_b),
            "a transition keeps both clips concurrently live — they must not share a cursor"
        );
    }

    /// "One clip finishes while the other remains active": the remaining
    /// consumer RETAINS its provider.
    ///
    /// An unchanged project must hand back the SAME provider instances — a
    /// cursor reopened on every snapshot is a decoder restarted on every
    /// snapshot, and the frame it is decoding is the one being asked for.
    #[test]
    fn an_unchanged_project_reuses_its_cursors() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let project = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 2000.0),
            clip_at("b", "video", VIDEO_SRC, 1000.0, 3000.0),
        ]);
        let first = cache.snapshot(&project);
        let second = cache.snapshot(&project);
        assert_eq!(cache.failed_count(), 0);

        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        for key in [&key_a, &key_b] {
            let before = first.get(key).expect("resolves in the first snapshot");
            let after = second.get(key).expect("resolves in the second snapshot");
            assert!(
                Arc::ptr_eq(before, after),
                "the remaining consumer must retain its provider across snapshots"
            );
        }
    }

    /// The re-binding case: once the first clip stops overlapping the second,
    /// the two may share ONE cursor — and the map must re-bind BOTH keys to
    /// it. A stale binding would leave the second clip on a cursor that the
    /// project no longer justifies (or, worse, on the wrong one).
    #[test]
    fn a_clip_that_stops_overlapping_shares_the_remaining_consumer_s_cursor() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let overlapping = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 2000.0),
            clip_at("b", "video", VIDEO_SRC, 1000.0, 3000.0),
        ]);
        let first = cache.snapshot(&overlapping);
        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        assert!(!Arc::ptr_eq(
            first.get(&key_a).expect("a resolves"),
            first.get(&key_b).expect("b resolves"),
        ));

        // Clip "a" moves away: the two no longer conflict.
        let apart = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 1000.0),
            clip_at("b", "video", VIDEO_SRC, 2000.0, 3000.0),
        ]);
        let second = cache.snapshot(&apart);
        let provider_a = second.get(&key_a).expect("a still resolves");
        let provider_b = second.get(&key_b).expect("b still resolves");
        assert!(
            Arc::ptr_eq(provider_a, provider_b),
            "once the clips no longer overlap they may share one cursor, and the map must re-bind both keys"
        );
    }

    /// END-TO-END for a TWO-VIDEO DISSOLVE through the real provider cache.
    ///
    /// `transition_chain` proves blend pixels with synthetic solid-colour
    /// providers; this proves the runtime path the native preview actually
    /// uses: `MediaProviderCache::snapshot` must keep TWO independent cursors
    /// on the one fixture file live across the transition (the
    /// additive-dissolve defect was a single shared cursor whose reposition
    /// made the outgoing peek miss), ffmpeg must decode both, and the render
    /// must blend them. At the exact cut, linear easing means progress is
    /// precisely 0.5. MEASURED NATIVE BEHAVIOUR (2026-10-18): BETWEEN dissolves
    /// take the TWO-layer opacity path documented at `transition_eval.rs:561`
    /// (no Transition node; outgoing opacity (1-p) drawn under incoming
    /// opacity p), which over the black background composites to EXACTLY
    /// `M(p) = (1-p)^2*A + p*B` — at the cut that is `0.25*A + 0.5*B`, so the
    /// monitor loses a `p*(1-p)` energy share and dips ~25% darker mid-window
    /// (mean luma 127 → 94 → 125 across this fixture's window). The formula
    /// below pins that native product so any change to the blend math is a
    /// conscious one; whether the browser reference shares the dip could not
    /// be measured here (no browser in this environment) and remains an OPEN
    /// parity question.
    #[test]
    fn a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache() {
        require_ffmpeg();
        let fixture = video_fixture();
        assert!(
            fixture.is_file(),
            "video fixture missing: {}",
            fixture.display()
        );
        let dir = fixture
            .parent()
            .expect("fixture has a parent dir")
            .to_path_buf();

        let project = two_clip_dissolve_project();
        let cache = MediaProviderCache::new(dir);
        let providers = cache.snapshot(&project);
        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        assert_eq!(
            cache.failed_count(),
            0,
            "no decode failures: {:?}",
            cache.unresolved_sources()
        );
        assert!(
            providers.contains_key(&key_a),
            "the outgoing cursor must resolve: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );
        assert!(
            providers.contains_key(&key_b),
            "the incoming cursor must resolve independently — this is the \
             cursor the additive-dissolve defect starved: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );

        let render = |p: &Project, t: f64| {
            octavius_playback::scene::render_monitor_with_providers(
                p, t, FIXTURE_W, FIXTURE_H, &providers,
            )
            .expect("render")
            .rgba
        };
        // Witness project: same clips, no transition — the pure source frames
        // the window composites. Shares the provider map (keys are per clip).
        let witness = {
            let mut w = project.clone();
            let id = w.transitions.values().next().expect("dissolve").id.clone();
            octavius_core::reducer::reduce(&mut w, octavius_core::commands::remove_transition(&id));
            w
        };

        let dev = |a: &[u8], b: &[u8]| -> f64 {
            a.iter()
                .zip(b.iter())
                .map(|(x, y)| (*x as f64 - *y as f64).abs())
                .sum::<f64>()
                / a.len() as f64
        };

        // Window boundaries: p=0 and p=1 must render the pure sources.
        let m0 = render(&project, 750.0);
        let w0 = render(&witness, 750.0);
        assert!(
            dev(&m0, &w0) < 0.5,
            "the window's first frame must be pure outgoing (dev={:.3})",
            dev(&m0, &w0)
        );
        let m1 = render(&project, 1250.0);
        let w1 = render(&witness, 1250.0);
        assert!(
            dev(&m1, &w1) < 0.5,
            "the window's last frame must be pure incoming (dev={:.3})",
            dev(&m1, &w1)
        );

        let wa = render(&witness, 999.0); // outgoing A, last frame before the cut
        let wb = render(&witness, 1000.0); // incoming B, first frame (media 1500)
        let m = render(&project, 1000.0); // mid-window: progress exactly 0.5

        let d = dev(&wa, &wb);
        assert!(
            d > 2.0,
            "the two witness frames must genuinely differ or this test cannot \
             tell a blend from one source (mean |A-B| = {d:.2})"
        );
        assert!(
            dev(&m, &wa) > d * 0.5 && dev(&m, &wb) > d * 0.5,
            "mid frame must replicate NEITHER source alone: |M-A|={:.2} \
             |M-B|={:.2} (spread {d:.2})",
            dev(&m, &wa),
            dev(&m, &wb)
        );

        // The two-layer opacity law itself: at p=0.5 over black the native
        // compositor must produce exactly M = 0.25*A + 0.5*B (measured note
        // above). A starved incoming cursor, a dropped outgoing layer, or a
        // switch to ideal equal-parts mixing would all move this number.
        // Colour channels only: both sources are opaque, but the composite's
        // stored α at p=0.5 is p+(1-p)^2 = 0.75, which the straight formula
        // would predict at 191 while the canvas keeps 255 — a constant 64-gap
        // on one channel of four that swamps the colour residual.
        let two_layer = m
            .chunks_exact(4)
            .zip(wa.chunks_exact(4))
            .zip(wb.chunks_exact(4))
            .map(|((mm, aa), bb)| {
                (0..3)
                    .map(|c| {
                        // The compositor works in linear light: apply the
                        // two-layer opacity law there, then re-encode to sRGB
                        // before comparing with the stored canvas bytes.
                        let to_linear = |v: u8| -> f64 {
                            let c = v as f64 / 255.0;
                            if c <= 0.04045 {
                                c / 12.92
                            } else {
                                ((c + 0.055) / 1.055).powf(2.4)
                            }
                        };
                        let to_srgb = |c: f64| -> f64 {
                            let v = if c <= 0.003_130_8 {
                                12.92 * c
                            } else {
                                1.055 * c.powf(1.0 / 2.4) - 0.055
                            };
                            v * 255.0
                        };
                        let pred =
                            to_srgb(0.25 * to_linear(aa[c]) + 0.5 * to_linear(bb[c]));
                        (mm[c] as f64 - pred).abs()
                    })
                    .sum::<f64>()
            })
            .sum::<f64>()
            / (wa.len() / 4 * 3) as f64;
        assert!(
            two_layer < 2.0,
            "mid frame must equal the two-layer opacity product 0.25*A + \
             0.5*B: mean colour |M - pred| = {two_layer:.3}"
        );

        // R-01: per-sample, time-varying source model. Both sources move through
        // their media during the window, so B must be evaluated at each t, and A
        // comes from an outgoing-only project (the witness shows B after the cut).
        // The production progress is verified: p = (t - 750) / 500, clamped.
        let a_only = {
            let mut w = project.clone();
            w.transitions.clear();
            w.clips.remove("b");
            for track in w.tracks.values_mut() {
                track.clip_ids.retain(|id| id != "b");
            }
            // The transition extends the outgoing clip past its display end
            // (adjusted_outgoing), so the reference project must too.
            if let Some(c) = w.clips.get_mut("a") {
                c.display.to = 1250.0;
            }
            w
        };
        let to_linear = |v: u8| -> f64 {
            let c = v as f64 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let to_srgb = |c: f64| -> f64 {
            let v = if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
            v * 255.0
        };
        for t in [1000.0_f64, 1125.0, 1187.0] {
            let p = ((t - 750.0) / 500.0).clamp(0.0, 1.0);
            let at = render(&a_only, t);
            let bt = render(&witness, t);
            let mt = render(&project, t);
            let (mut sum, mut max, mut n) = (0.0_f64, 0.0_f64, 0usize);
            for ((pa, pb), pm) in at.chunks_exact(4).zip(bt.chunks_exact(4)).zip(mt.chunks_exact(4)) {
                for c in 0..3 {
                    let expected = to_srgb(
                        (1.0 - p) * (1.0 - p) * to_linear(pa[c]) + p * to_linear(pb[c]),
                    );
                    let err = (pm[c] as f64 - expected).abs();
                    sum += err;
                    max = max.max(err);
                    n += 1;
                }
            }
            let mean = sum / n as f64;
            eprintln!("R-01 t={t} p={p:.4} mean_err={mean:.3} max_err={max:.3}");
            assert!(
                mean < 2.0,
                "blend must match the linear-light law at p={p:.4}: mean error {mean:.3} (t={t})"
            );
        }

        // Outside the window the dissolve must not touch a single pixel.
        assert!(
            dev(&render(&witness, 500.0), &render(&project, 500.0)) < 2.0,
            "before the window: the dissolve leaves pure A alone"
        );
        assert!(
            dev(&render(&witness, 1600.0), &render(&project, 1600.0)) < 2.0,
            "after the window: the dissolve leaves pure B alone"
        );
    }

    /// PROVIDER ALLOCATION — the heart of the additive-dissolve defect.
    ///
    /// Two clips on ONE source may share a decoder cursor only when they can
    /// never be live together. The defect was a single cursor serving both the
    /// outgoing and incoming clips of a transition, so the incoming clip's
    /// `ensure_live_shared` repositioned the one cursor and the outgoing clip's
    /// peek missed. This pins that overlapping clips — and clips joined by a
    /// transition — receive independent cursors, while clips that never coexist
    /// still share one.
    #[test]
    fn same_source_clips_get_cursors_by_actual_positional_need() {
        // Non-overlapping clips on one source: one cursor is enough, and it is
        // the source's primary (it answers the plain-`src` key too).
        let project = project_with(vec![
            clip_at("a", "video", "shared.mp4", 0.0, 1000.0),
            clip_at("b", "video", "shared.mp4", 2000.0, 3000.0),
        ]);
        let slots = allocate_provider_slots(&project);
        assert_eq!(
            slots.len(),
            1,
            "clips that are never live together must share one cursor"
        );
        assert_eq!(slots[0].keys.len(), 2, "both clips route to that cursor");
        assert!(slots[0].primary, "the only cursor is the source's primary");
        assert!(slots[0]
            .keys
            .contains(&ner_evaluation::provider_key_for("shared.mp4", "a")));
        assert!(slots[0]
            .keys
            .contains(&ner_evaluation::provider_key_for("shared.mp4", "b")));

        // Overlapping clips on one source: independent cursors.
        let project = project_with(vec![
            clip_at("a", "video", "shared.mp4", 0.0, 2000.0),
            clip_at("b", "video", "shared.mp4", 1000.0, 3000.0),
        ]);
        let slots = allocate_provider_slots(&project);
        assert_eq!(
            slots.len(),
            2,
            "overlapping clips must never share a cursor"
        );
        assert!(slots[0].primary);
        assert!(!slots[1].primary, "only one cursor per source is primary");

        // Touching (adjacent) clips joined by a transition: independent cursors,
        // even though their display ranges only touch. This is the dissolve shape.
        let mut project = project_with(vec![
            clip_at("a", "video", "shared.mp4", 0.0, 1000.0),
            clip_at("b", "video", "shared.mp4", 1000.0, 2000.0),
        ]);
        project
            .transitions
            .insert("t1".to_string(), transition("a", "b"));
        let slots = allocate_provider_slots(&project);
        assert_eq!(
            slots.len(),
            2,
            "a transition keeps both clips concurrently live across the overlap"
        );
    }