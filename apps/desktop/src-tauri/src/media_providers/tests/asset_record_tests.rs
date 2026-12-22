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

    /// Proxy selection policy at the resolver: preview may follow an active
    /// proxy; export never does; a selected-but-invalid proxy fails loudly.
    #[test]
    fn proxy_selection_prefers_the_active_proxy_for_preview_only() {
        let root = scope_test_root("proxy-selection");
        let dir = project_assets_dir_for(&root, "project-a");
        let original = dir.join("clip.png");
        write_png(&original, 4, 4, [255, 0, 0, 255]);
        let proxy_dir = root.join("proxies");
        std::fs::create_dir_all(&proxy_dir).unwrap();
        let proxy = proxy_dir.join("clip_720.png");
        write_png(&proxy, 2, 2, [0, 0, 255, 255]);

        let clip_entry = clip_with_asset(
            "c1",
            Some("asset-a"),
            &original.to_string_lossy(),
            Some(&original.to_string_lossy()),
        );
        let project = project_with_assets(
            "project-a",
            vec![media_asset("asset-a", &original)],
            vec![clip_entry.clone()],
        );
        let id = octavius_media::AssetId::new("asset-a");
        let mut reg = octavius_media::AssetRegistry::new();
        reg.insert(octavius_media::AssetRecord {
            id: id.clone(),
            kind: octavius_media::AssetKind::Image,
            path: original.to_string_lossy().into_owned(),
            hash: String::new(),
            duration_ms: None,
            width: None,
            height: None,
            fps: None,
            rotation_deg: None,
            vfr: false,
        });
        let clip = &project.clips["c1"];

        // Proxy inactive: both selections use the original.
        assert_eq!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Preview, Some(&reg)).unwrap(),
            original
        );
        assert_eq!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Export, Some(&reg)).unwrap(),
            original
        );

        // Proxy active: preview follows it.
        reg.attach_proxy(octavius_media::registry::ProxyBinding {
            original_id: id.clone(),
            proxy_path: proxy.to_string_lossy().into_owned(),
            width: 2,
            height: 2,
            active: true,
        })
        .unwrap();
        assert_eq!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Preview, Some(&reg)).unwrap(),
            proxy
        );
        // Export while the proxy is active: still the original.
        assert_eq!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Export, Some(&reg)).unwrap(),
            original
        );

        // Missing selected proxy: explicit error, never a fallback.
        reg.attach_proxy(octavius_media::registry::ProxyBinding {
            original_id: id.clone(),
            proxy_path: proxy_dir.join("missing.png").to_string_lossy().into_owned(),
            width: 2,
            height: 2,
            active: true,
        })
        .unwrap();
        assert!(matches!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Preview, Some(&reg)),
            Err(AssetResolutionError::SourceNotReadable { .. })
        ));

        // Relative proxy path is rejected like any record path.
        reg.attach_proxy(octavius_media::registry::ProxyBinding {
            original_id: id.clone(),
            proxy_path: "relative/proxy.png".into(),
            width: 2,
            height: 2,
            active: true,
        })
        .unwrap();
        assert!(matches!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Preview, Some(&reg)),
            Err(AssetResolutionError::AssetPathMismatch { .. })
        ));

        // Project reload: the association is keyed by asset id in the registry,
        // so the reloaded project keeps it.
        reg.attach_proxy(octavius_media::registry::ProxyBinding {
            original_id: id.clone(),
            proxy_path: proxy.to_string_lossy().into_owned(),
            width: 2,
            height: 2,
            active: true,
        })
        .unwrap();
        let reloaded = project_with_assets(
            "project-a",
            vec![media_asset("asset-a", &original)],
            vec![clip_entry],
        );
        assert_eq!(
            resolve_clip_asset_for_selection(&reloaded, &reloaded.clips["c1"], &dir, SourceSelection::Preview, Some(&reg)).unwrap(),
            proxy
        );

        // Toggle off: selection returns to the original.
        reg.set_proxy_active(&id, false).unwrap();
        assert_eq!(
            resolve_clip_asset_for_selection(&reloaded, &reloaded.clips["c1"], &dir, SourceSelection::Preview, Some(&reg)).unwrap(),
            original
        );
    }

    /// E5: the PERSISTED proxy on the project asset is authoritative for
    /// selection - no runtime registry is consulted for that asset - and the
    /// association survives save/reload because it is project state.
    #[test]
    fn persisted_proxy_is_authoritative_for_selection_and_survives_reload() {
        use octavius_core::model::{MediaProxy, MediaProxyStatus};

        let root = scope_test_root("persisted-proxy");
        let dir = project_assets_dir_for(&root, "project-a");
        let original = dir.join("clip.png");
        write_png(&original, 4, 4, [255, 0, 0, 255]);
        let proxy_dir = root.join("proxies");
        std::fs::create_dir_all(&proxy_dir).unwrap();
        let proxy_file = proxy_dir.join("clip_720.png");
        write_png(&proxy_file, 2, 2, [0, 0, 255, 255]);

        let mk_proxy = |active: bool, status: MediaProxyStatus, path: &std::path::Path| MediaProxy {
            proxy_asset_id: "proxy-a".into(),
            blob_hash: "a".repeat(64),
            path: path.to_string_lossy().into_owned(),
            width: 2,
            height: 2,
            profile_id: "prof".into(),
            generator_version: 1,
            source_content_hash: None,
            active,
            status,
        };
        let clip_entry = clip_with_asset(
            "c1",
            Some("asset-a"),
            &original.to_string_lossy(),
            Some(&original.to_string_lossy()),
        );
        let mut asset = media_asset("asset-a", &original);
        asset.proxy = Some(mk_proxy(true, MediaProxyStatus::Ready, &proxy_file));
        let project = project_with_assets("project-a", vec![asset], vec![clip_entry]);
        let clip = &project.clips["c1"];

        // No runtime registry at all: the persisted field alone decides.
        assert_eq!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Preview, None).unwrap(),
            proxy_file
        );
        assert_eq!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Export, None).unwrap(),
            original,
            "export always resolves the original"
        );

        // Save/reload: the association is project state, so it survives.
        let raw = serde_json::to_string(&project).unwrap();
        let reloaded: octavius_core::model::Project = serde_json::from_str(&raw).unwrap();
        assert_eq!(
            resolve_clip_asset_for_selection(&reloaded, &reloaded.clips["c1"], &dir, SourceSelection::Preview, None).unwrap(),
            proxy_file
        );

        // Inactive: preview returns to the original.
        let mut inactive = project.clone();
        inactive.media_assets[0].proxy.as_mut().unwrap().active = false;
        assert_eq!(
            resolve_clip_asset_for_selection(&inactive, &inactive.clips["c1"], &dir, SourceSelection::Preview, None).unwrap(),
            original
        );

        // Stale / Failed: fall back to the original.
        for status in [
            MediaProxyStatus::Stale { reason: "original changed".into() },
            MediaProxyStatus::Failed { reason: "encode failed".into() },
        ] {
            let mut p = project.clone();
            p.media_assets[0].proxy.as_mut().unwrap().status = status;
            assert_eq!(
                resolve_clip_asset_for_selection(&p, &p.clips["c1"], &dir, SourceSelection::Preview, None).unwrap(),
                original
            );
        }

        // Missing, or Ready-but-vanished: explicit error, never a fallback.
        let mut missing = project.clone();
        missing.media_assets[0].proxy.as_mut().unwrap().status =
            MediaProxyStatus::Missing { checked_at_ms: 1 };
        assert!(matches!(
            resolve_clip_asset_for_selection(&missing, &missing.clips["c1"], &dir, SourceSelection::Preview, None),
            Err(AssetResolutionError::SourceNotReadable { .. })
        ));
        let mut vanished = project.clone();
        vanished.media_assets[0].proxy.as_mut().unwrap().path =
            proxy_dir.join("gone.png").to_string_lossy().into_owned();
        assert!(matches!(
            resolve_clip_asset_for_selection(&vanished, &vanished.clips["c1"], &dir, SourceSelection::Preview, None),
            Err(AssetResolutionError::SourceNotReadable { .. })
        ));
    }

    /// The ACTUAL provider (decoder input) follows the preview proxy while
    /// export keeps decoding the original. Dimensions prove which file opened.
    #[test]
    fn preview_snapshot_decodes_the_active_proxy_while_export_keeps_the_original() {
        let root = scope_test_root("proxy-decoder");
        let dir = project_assets_dir_for(&root, "project-a");
        let original = dir.join("clip.png");
        write_png(&original, 4, 4, [255, 0, 0, 255]);
        let proxy_dir = root.join("proxies");
        std::fs::create_dir_all(&proxy_dir).unwrap();
        let proxy = proxy_dir.join("clip_720.png");
        write_png(&proxy, 2, 2, [0, 0, 255, 255]);

        let clip_entry = clip_with_asset(
            "c1",
            Some("asset-a"),
            &original.to_string_lossy(),
            Some(&original.to_string_lossy()),
        );
        let project = project_with_assets(
            "project-a",
            vec![media_asset("asset-a", &original)],
            vec![clip_entry],
        );

        let id = octavius_media::AssetId::new("asset-a");
        let mut reg = octavius_media::AssetRegistry::new();
        reg.insert(octavius_media::AssetRecord {
            id: id.clone(),
            kind: octavius_media::AssetKind::Image,
            path: original.to_string_lossy().into_owned(),
            hash: String::new(),
            duration_ms: None,
            width: None,
            height: None,
            fps: None,
            rotation_deg: None,
            vfr: false,
        });
        reg.attach_proxy(octavius_media::registry::ProxyBinding {
            original_id: id.clone(),
            proxy_path: proxy.to_string_lossy().into_owned(),
            width: 2,
            height: 2,
            active: true,
        })
        .unwrap();

        let cache = MediaProviderCache::new(dir.clone());
        let deadline = Instant::now() + Duration::from_secs(5);
        let key = ner_evaluation::provider_key_for(&original.to_string_lossy(), "c1");

        let preview = cache.snapshot_with_selection(&project, deadline, SourceSelection::Preview, Some(&reg));
        assert_eq!(
            preview.providers().get(&key).expect("preview provider").dimensions(),
            (2, 2),
            "preview must open the PROXY file"
        );

        let export = cache.snapshot_with_selection(&project, deadline, SourceSelection::Export, Some(&reg));
        assert_eq!(
            export.providers().get(&key).expect("export provider").dimensions(),
            (4, 4),
            "export must open the ORIGINAL file"
        );

        // Toggle off: the next preview snapshot must not present the proxy decoder.
        reg.set_proxy_active(&id, false).unwrap();
        let toggled = cache.snapshot_with_selection(&project, deadline, SourceSelection::Preview, Some(&reg));
        assert_eq!(
            toggled.providers().get(&key).expect("toggled provider").dimensions(),
            (4, 4),
            "disabling the proxy must invalidate the decoder and reopen the original"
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

    // -----------------------------------------------------------------------
    // Export source selection (W3): export is the original, always.
    // -----------------------------------------------------------------------

    use octavius_core::model::{MediaProxy, MediaProxyStatus};

    /// A persisted proxy for the export-selection tests: one shape, varied
    /// only by activation and lifecycle state.
    fn proxy_fixture(path: &Path, active: bool, status: MediaProxyStatus) -> MediaProxy {
        MediaProxy {
            proxy_asset_id: "proxy-a".into(),
            blob_hash: "b".repeat(64),
            path: path.to_string_lossy().into_owned(),
            width: 2,
            height: 2,
            profile_id: "preview-720".into(),
            generator_version: 1,
            source_content_hash: None,
            active,
            status,
        }
    }

    /// A project with one clip and one registered asset, plus the matching
    /// original and an on-disk proxy. Original and proxy differ in size, so a
    /// decoded result proves which file a consumer chose.
    fn export_selection_fixture(name: &str) -> (PathBuf, PathBuf, PathBuf, Project) {
        let root = scope_test_root(name);
        let dir = project_assets_dir_for(&root, "project-a");
        let original = dir.join("clip.png");
        write_png(&original, 4, 4, [255, 0, 0, 255]);
        let proxy_dir = root.join("proxies");
        std::fs::create_dir_all(&proxy_dir).expect("create proxy dir");
        let proxy = proxy_dir.join("clip_720.png");
        write_png(&proxy, 2, 2, [0, 0, 255, 255]);

        let clip = clip_with_asset(
            "c1",
            Some("asset-a"),
            &original.to_string_lossy(),
            Some(&original.to_string_lossy()),
        );
        let project = project_with_assets(
            "project-a",
            vec![media_asset("asset-a", &original)],
            vec![clip],
        );
        (dir, original, proxy, project)
    }

    /// A legacy runtime-registry record, used to prove the registry is not
    /// consulted for an asset that carries a persisted proxy.
    fn runtime_registry_entry(id: &str, path: &Path) -> octavius_media::AssetRecord {
        octavius_media::AssetRecord {
            id: octavius_media::AssetId::new(id),
            kind: octavius_media::AssetKind::Image,
            path: path.to_string_lossy().into_owned(),
            hash: String::new(),
            duration_ms: None,
            width: None,
            height: None,
            fps: None,
            rotation_deg: None,
            vfr: false,
        }
    }

    /// EXPORT 1: an active, Ready, PRESENT proxy is a preview-only
    /// optimization - export still selects the original.
    #[test]
    fn export_selects_the_original_while_an_active_ready_proxy_is_present() {
        let (dir, original, proxy, mut project) =
            export_selection_fixture("export-active-ready");
        project.media_assets[0].proxy =
            Some(proxy_fixture(&proxy, true, MediaProxyStatus::Ready));
        let clip = &project.clips["c1"];

        // The proxy is genuinely eligible: preview follows it.
        assert_eq!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Preview, None).unwrap(),
            proxy,
            "the fixture must be an active, Ready, present proxy"
        );
        // Export ignores it.
        assert_eq!(
            resolve_clip_asset_for_selection(&project, clip, &dir, SourceSelection::Export, None).unwrap(),
            original,
            "export must select the original even while the proxy is active and Ready"
        );
    }

    /// EXPORT 2: every persisted proxy state selects the original for export.
    /// A proxy is a preview optimization, so a broken one must never fail or
    /// redirect a final render.
    #[test]
    fn export_selects_the_original_in_every_persisted_proxy_state() {
        let (dir, original, proxy, project) =
            export_selection_fixture("export-all-states");
        let vanished = proxy.with_file_name("vanished_720.png");
        let states = vec![
            ("active Ready", proxy_fixture(&proxy, true, MediaProxyStatus::Ready)),
            ("inactive Ready", proxy_fixture(&proxy, false, MediaProxyStatus::Ready)),
            (
                "active Missing",
                proxy_fixture(&proxy, true, MediaProxyStatus::Missing { checked_at_ms: 1 }),
            ),
            (
                "active Stale",
                proxy_fixture(&proxy, true, MediaProxyStatus::Stale { reason: "original changed".into() }),
            ),
            (
                "active Failed",
                proxy_fixture(&proxy, true, MediaProxyStatus::Failed { reason: "encode failed".into() }),
            ),
            (
                "active Ready, file vanished",
                proxy_fixture(&vanished, true, MediaProxyStatus::Ready),
            ),
        ];
        for (label, persisted) in states {
            let mut p = project.clone();
            p.media_assets[0].proxy = Some(persisted);
            match resolve_clip_asset_for_selection(&p, &p.clips["c1"], &dir, SourceSelection::Export, None) {
                Ok(selected) => assert_eq!(
                    selected, original,
                    "export in state '{label}' must select the original"
                ),
                Err(error) => panic!("export in state '{label}' must not error, got: {error}"),
            }
        }
    }

    /// EXPORT 3: the persisted proxy is project state. A save/reload keeps its
    /// metadata exactly, and the selection it produces is unchanged.
    #[test]
    fn persisted_proxy_metadata_and_export_selection_survive_save_and_reload() {
        let (dir, original, proxy, mut project) = export_selection_fixture("export-reload");
        project.media_assets[0].proxy =
            Some(proxy_fixture(&proxy, true, MediaProxyStatus::Ready));
        let preview = |p: &Project| {
            resolve_clip_asset_for_selection(p, &p.clips["c1"], &dir, SourceSelection::Preview, None)
        };
        let export = |p: &Project| {
            resolve_clip_asset_for_selection(p, &p.clips["c1"], &dir, SourceSelection::Export, None)
        };

        assert_eq!(preview(&project).unwrap(), proxy);
        assert_eq!(export(&project).unwrap(), original);

        let raw = serde_json::to_string(&project).unwrap();
        let reloaded: Project = serde_json::from_str(&raw).unwrap();
        assert_eq!(
            reloaded.media_assets[0].proxy, project.media_assets[0].proxy,
            "the proxy metadata must round-trip through save/reload"
        );
        assert_eq!(
            preview(&reloaded).unwrap(), proxy,
            "preview selection must be unchanged after reload"
        );
        assert_eq!(
            export(&reloaded).unwrap(), original,
            "export selection must be unchanged after reload"
        );

        // Every lifecycle state also survives serde unchanged and keeps
        // export on the original.
        for status in [
            MediaProxyStatus::Ready,
            MediaProxyStatus::Missing { checked_at_ms: 1 },
            MediaProxyStatus::Stale { reason: "original changed".into() },
            MediaProxyStatus::Failed { reason: "encode failed".into() },
        ] {
            let mut p = reloaded.clone();
            p.media_assets[0].proxy = Some(proxy_fixture(&proxy, true, status));
            let raw = serde_json::to_string(&p).unwrap();
            let again: Project = serde_json::from_str(&raw).unwrap();
            assert_eq!(again.media_assets[0].proxy, p.media_assets[0].proxy);
            assert_eq!(export(&again).unwrap(), original);
        }
    }

    /// EXPORT 4: a selected-but-missing proxy is an explicit PREVIEW error and
    /// still an original for EXPORT - the two selections disagree by design.
    #[test]
    fn preview_with_a_missing_selected_proxy_errors_while_export_returns_the_original() {
        let (dir, original, proxy, mut project) =
            export_selection_fixture("export-missing-proxy");

        // Recorded as Missing.
        project.media_assets[0].proxy =
            Some(proxy_fixture(&proxy, true, MediaProxyStatus::Missing { checked_at_ms: 1 }));
        assert!(
            matches!(
                resolve_clip_asset_for_selection(&project, &project.clips["c1"], &dir, SourceSelection::Preview, None),
                Err(AssetResolutionError::SourceNotReadable { .. })
            ),
            "a selected Missing proxy must fail preview loudly"
        );
        assert_eq!(
            resolve_clip_asset_for_selection(&project, &project.clips["c1"], &dir, SourceSelection::Export, None).unwrap(),
            original,
            "export must not inherit the preview error"
        );

        // Ready, but the proxy file vanished from disk.
        let vanished = proxy.with_file_name("vanished_720.png");
        project.media_assets[0].proxy =
            Some(proxy_fixture(&vanished, true, MediaProxyStatus::Ready));
        assert!(
            matches!(
                resolve_clip_asset_for_selection(&project, &project.clips["c1"], &dir, SourceSelection::Preview, None),
                Err(AssetResolutionError::SourceNotReadable { .. })
            ),
            "a selected proxy whose file vanished must fail preview loudly"
        );
        assert_eq!(
            resolve_clip_asset_for_selection(&project, &project.clips["c1"], &dir, SourceSelection::Export, None).unwrap(),
            original,
            "export must not inherit the preview error"
        );
    }

    /// EXPORT 5: when the asset carries a persisted proxy, the runtime
    /// registry is not consulted at all - not for preview and not for export -
    /// even when it is bound to different, existing files.
    #[test]
    fn the_runtime_registry_is_ignored_when_the_asset_carries_a_persisted_proxy() {
        let (dir, original, proxy, mut project) =
            export_selection_fixture("export-registry-ignored");
        project.media_assets[0].proxy =
            Some(proxy_fixture(&proxy, true, MediaProxyStatus::Ready));

        // The registry disagrees with the project on BOTH paths and has an
        // active proxy of its own: a legacy fallback that must never win.
        let decoy_original = dir.join("other-clip.png");
        write_png(&decoy_original, 8, 8, [0, 255, 0, 255]);
        let decoy_proxy = dir.join("other-clip_720.png");
        write_png(&decoy_proxy, 1, 1, [255, 255, 0, 255]);
        let id = octavius_media::AssetId::new("asset-a");
        let mut reg = octavius_media::AssetRegistry::new();
        reg.insert(runtime_registry_entry("asset-a", &decoy_original));
        reg.attach_proxy(octavius_media::registry::ProxyBinding {
            original_id: id,
            proxy_path: decoy_proxy.to_string_lossy().into_owned(),
            width: 1,
            height: 1,
            active: true,
        })
        .unwrap();

        assert_eq!(
            resolve_clip_asset_for_selection(&project, &project.clips["c1"], &dir, SourceSelection::Preview, Some(&reg)).unwrap(),
            proxy,
            "preview must follow the PERSISTED proxy, not the registry's"
        );
        assert_eq!(
            resolve_clip_asset_for_selection(&project, &project.clips["c1"], &dir, SourceSelection::Export, Some(&reg)).unwrap(),
            original,
            "export must resolve the original, not the registry's path"
        );

        // With the persisted proxy inactive the answer is the original - still
        // not the registry's active proxy.
        project.media_assets[0].proxy.as_mut().unwrap().active = false;
        assert_eq!(
            resolve_clip_asset_for_selection(&project, &project.clips["c1"], &dir, SourceSelection::Preview, Some(&reg)).unwrap(),
            original,
            "an inactive persisted proxy falls back to the original, never to the registry"
        );
    }