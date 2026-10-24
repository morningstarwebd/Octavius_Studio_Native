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


    /// The project's OWN record wins over the clip's stale absolute path. A
    /// duplicated project keeps the old `nativePath` on its clips, and the
    /// record is what says which file this project means.
    ///
    /// The two files have different sizes, so the decoded dimensions prove
    /// WHICH file was opened.
    #[test]
    fn a_registered_asset_is_opened_from_the_projects_own_record() {
        let root = scope_test_root("record-wins");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);
        let media_b = dir_b.join("clip.png");
        write_png(&media_b, 8, 8, [0, 255, 0, 255]);

        // The clip still carries project A's absolute path, but names the
        // asset this project registered.
        let clip = clip_with_asset(
            "c1",
            Some("asset-b"),
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets(
            "project-b",
            vec![media_asset("asset-b", &media_b)],
            vec![clip],
        );

        let cache = MediaProviderCache::new(dir_b.clone());
        let providers = cache.snapshot(&project_b);
        assert_eq!(cache.failed_count(), 0, "the project's own record must open");

        let key = ner_evaluation::provider_key_for(&media_a.to_string_lossy(), "c1");
        let provider = providers
            .get(&key)
            .expect("the provider must be keyed by the clip's provider_key");
        assert_eq!(
            provider.dimensions(),
            (8, 8),
            "the project's OWN file must be decoded, not the clip's stale path"
        );
    }

    /// A LOST ASSET RECORD MUST NOT BRICK A CLIP WHOSE FILE IS STILL HERE.
    ///
    /// The registry lost the row — a restore that dropped it, a re-import
    /// under a new id, a project swap — but the clip still names a file that
    /// lives INSIDE this project's assets dir. The scope rule is a
    /// containment check, so that file IS this project's file and the clip can
    /// be served from it. Refusing here produced a blank frame with a
    /// "clip not shown" badge while the file sat untouched in the project.
    #[test]
    fn a_clip_whose_asset_record_was_lost_still_resolves_through_its_project_owned_path() {
        let root = scope_test_root("lost-record");
        let dir = project_assets_dir_for(&root, "project-a");

        let media = dir.join("clip.png");
        write_png(&media, 4, 4, [255, 0, 0, 255]);

        // The clip names an asset the project does NOT have, and stores the
        // project-owned path as its own native path.
        let clip = clip_with_asset(
            "c1",
            Some("asset-that-was-lost"),
            &media.to_string_lossy(),
            Some(&media.to_string_lossy()),
        );
        let project = project_with_assets("project-a", vec![], vec![clip]);

        let resolved = resolve_clip_asset_in_project(&project, &project.clips["c1"], &dir)
            .expect("a clip whose file is inside the project must still resolve");
        assert_eq!(
            resolved,
            media.canonicalize().expect("canonical"),
            "the resolution must be the project's OWN file"
        );
    }

    /// The repair is a REPAIR, not a hole in the scope rule: a clip whose
    /// asset record is lost AND whose path points into another project is
    /// still refused. The cross-project guarantee is untouched.
    #[test]
    fn a_lost_asset_record_does_not_unlock_a_foreign_path() {
        let root = scope_test_root("lost-record-foreign");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_b = dir_b.join("clip.png");
        write_png(&media_b, 4, 4, [255, 0, 0, 255]);

        let clip = clip_with_asset(
            "c1",
            Some("asset-that-was-lost"),
            &media_b.to_string_lossy(),
            Some(&media_b.to_string_lossy()),
        );
        let project = project_with_assets("project-a", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project, &project.clips["c1"], &dir_a)
            .expect_err("a foreign path must stay refused");
        assert!(
            matches!(error, AssetResolutionError::AssetNotFoundInProject { .. }),
            "the refusal must stay the project-scoped one, got: {error}"
        );
    }

    /// A clip whose asset record was lost and which stores NO path at all
    /// cannot be repaired: there is nothing to open. It must still be
    /// refused, loudly, rather than silently resolved to a same-named file.
    #[test]
    fn a_lost_asset_record_with_no_path_at_all_is_refused() {
        let root = scope_test_root("lost-record-no-path");
        let dir = project_assets_dir_for(&root, "project-a");

        let clip = clip_with_asset("c1", Some("asset-that-was-lost"), "", None);
        let project = project_with_assets("project-a", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project, &project.clips["c1"], &dir)
            .expect_err("with nothing to open the clip must be refused");
        assert!(
            matches!(error, AssetResolutionError::AssetNotFoundInProject { .. }),
            "the refusal must name the missing record, got: {error}"
        );
    }

    /// THE REPAIR REPORT IS RATE-LIMITED, NOT SUPPRESSED.
    ///
    /// The repair path runs on every render request, so an unconditional
    /// warning turns one stale registry entry into a terminal flood. The
    /// report stands for a minute per (project, clip, asset) — and a clip
    /// that is fixed and then broken again still says so afterwards.
    #[test]
    fn a_missing_asset_record_is_reported_once_per_minute_not_never() {
        // The FIRST report for a condition is not a repeat.
        assert!(
            !repair_reported_recently("project-a", "clip-1", "asset-1"),
            "the first report of a missing record must not be suppressed"
        );
        // The SAME condition is a repeat right after.
        assert!(
            repair_reported_recently("project-a", "clip-1", "asset-1"),
            "the same missing record must not be reported again immediately"
        );
        // A DIFFERENT clip is a different condition.
        assert!(
            !repair_reported_recently("project-a", "clip-2", "asset-1"),
            "a different clip must get its own report"
        );
        // A DIFFERENT asset id is a different condition.
        assert!(
            !repair_reported_recently("project-a", "clip-1", "asset-2"),
            "a different asset id must get its own report"
        );
        // A DIFFERENT project is a different condition.
        assert!(
            !repair_reported_recently("project-b", "clip-1", "asset-1"),
            "a different project must get its own report"
        );
    }

    /// THE PASS CONDITION: AN APPLIED EFFECT MUST REACH THE NATIVE RENDER
    /// GRAPH AND CHANGE THE PRESENTED PIXELS.
    ///
    /// The chain under test:
    ///
    ///     reducer (ApplyEffect)
    ///       -> project.clips[].applied_effects
    ///       -> project_to_state -> snapshot_effects
    ///       -> ner-evaluation -> EvaluatedClip.effects
    ///       -> RenderGraphBuilder -> an EffectStack node
    ///       -> the GPU executor -> the presented pixels
    ///
    /// Every link is tested SOMEWHERE (the reducer in octavius-core, the
    /// evaluation in octavius-playback, the builder in ner-render-graph).
    /// This is the ONE test that proves they are CONNECTED. A clip whose
    /// effect the UI reports as applied while the Program Monitor renders the
    /// un-effected frame is invisible to a per-link test -- and it is the
    /// exact shape of the "the effect is on, nothing changes" report.
    ///
    /// The effect is applied through the REAL reducer, so this is the same
    /// path a dispatched APPLY_EFFECT command takes on its way into Rust.
    #[test]
    fn an_applied_effect_reaches_the_graph_and_changes_the_pixels() {
        const SIDE: u32 = 32;

        let dir = std::env::temp_dir().join("octavius-preview-effect");
        std::fs::create_dir_all(&dir).unwrap();
        write_png(&dir.join("solid-red.png"), SIDE, SIDE, [255, 0, 0, 255]);

        let mut project = media_project_with_src("solid-red.png", "image", SIDE, SIDE);
        let cache = MediaProviderCache::new(dir.clone());
        let providers = cache.snapshot(&project);

        // Mean red over the whole frame. Typed on &[u8] so this test does
        // not need a renderer type by name.
        let mean_red = |rgba: &[u8]| -> f64 {
            rgba.chunks_exact(4).map(|px| px[0] as f64).sum::<f64>() / (rgba.len() / 4) as f64
        };

        // BEFORE: a solid red frame.
        let before = octavius_playback::scene::render_monitor_with_providers(
            &project, 500.0, SIDE, SIDE, &providers,
        )
        .expect("render");
        let red_before = mean_red(&before.rgba);
        assert!(
            red_before > 200.0,
            "the fixture must paint solid red first (mean red {red_before:.1})"
        );

        // APPLY: through the real reducer, the same path the dispatched
        // command takes.
        let applied = octavius_core::reducer::reduce(
            &mut project,
            octavius_core::commands::EditorCommand::ApplyEffect {
                clipId: "c1".to_string(),
                effect: octavius_core::model::AppliedEffect {
                    id: "fx-invert".to_string(),
                    kind: "invert".to_string(),
                    params: serde_json::json!({ "amount": 1.0 }),
                    enabled: true,
                },
            },
        );
        assert!(applied, "the reducer must accept the effect");
        assert_eq!(
            project.clips["c1"].applied_effects.len(),
            1,
            "the effect must be ON THE CLIP: a clip whose effect list is empty \
             renders un-effected no matter what the graph builder does"
        );

        // AFTER: inverted red is cyan, so the RED channel must collapse.
        let after = octavius_playback::scene::render_monitor_with_providers(
            &project, 500.0, SIDE, SIDE, &providers,
        )
        .expect("render");
        let red_after = mean_red(&after.rgba);
        assert!(
            red_after < 80.0,
            "the applied effect must REACH THE PIXELS: red was {red_before:.1} and is {red_after:.1}. \
             A graph with no EffectStack node -- or an effect the executor skipped -- leaves the \
             frame untouched, and that is the 'the UI says the effect is on, the monitor shows \
             nothing' defect"
        );
    }