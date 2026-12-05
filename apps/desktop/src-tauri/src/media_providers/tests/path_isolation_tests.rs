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


    /// TWO PROJECTS, ONE PHYSICAL MEDIA. The same media stored in each
    /// project's own assets dir under its OWN asset record.
    ///
    /// Resolving a clip must answer with the record of the project being
    /// edited — never with the other project's file, and never with a file
    /// chosen by NAME.
    #[test]
    fn each_project_resolves_its_own_record_for_the_same_physical_media() {
        let root = scope_test_root("own-record");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        // The same media (same name, same content) stored by both projects.
        let media_a = dir_a.join("clip.png");
        let media_b = dir_b.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);
        write_png(&media_b, 4, 4, [255, 0, 0, 255]);

        let clip_a = clip_with_asset(
            "c1",
            Some("asset-a"),
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let clip_b = clip_with_asset(
            "c1",
            Some("asset-b"),
            &media_b.to_string_lossy(),
            Some(&media_b.to_string_lossy()),
        );
        let project_a = project_with_assets("project-a", vec![media_asset("asset-a", &media_a)], vec![clip_a]);
        let project_b = project_with_assets("project-b", vec![media_asset("asset-b", &media_b)], vec![clip_b]);

        let resolved_a = resolve_clip_asset_in_project(
            &project_a,
            &project_a.clips["c1"],
            &dir_a,
        )
        .expect("clip A must resolve inside project A");
        let resolved_b = resolve_clip_asset_in_project(
            &project_b,
            &project_b.clips["c1"],
            &dir_b,
        )
        .expect("clip B must resolve inside project B");

        assert_eq!(resolved_a, media_a, "project A resolves to project A's file");
        assert_eq!(resolved_b, media_b, "project B resolves to project B's file");
        assert_ne!(
            resolved_a, resolved_b,
            "each project must answer with its OWN record, never the other's file"
        );
    }

    /// A clip whose stored path points into ANOTHER project is REFUSED, and
    /// the same-named file inside the active project is NOT substituted for
    /// it. The substitution is the defect: it made a waveform show (or omit)
    /// audio for a file the mixer was not playing.
    #[test]
    fn a_path_pointing_into_another_project_is_refused_not_substituted() {
        let root = scope_test_root("foreign-path");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);
        // The SAME NAME inside the active project — the file the old code
        // silently substituted.
        let media_b = dir_b.join("clip.png");
        write_png(&media_b, 8, 8, [0, 255, 0, 255]);
        assert!(
            media_b.is_file(),
            "the file the old code would have substituted must exist, or this \
             test cannot detect the substitution"
        );

        let clip = clip_with_asset(
            "c1",
            None,
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project_b, &project_b.clips["c1"], &dir_b)
            .expect_err("a path from another project must be refused");
        match &error {
            AssetResolutionError::AssetPathMismatch {
                clip_id,
                asset_id,
                path,
                ..
            } => {
                assert_eq!(clip_id, "c1", "the refusal must name the clip");
                assert_eq!(asset_id, NO_ASSET_ID);
                assert_eq!(path, "clip.png", "only the file NAME may travel");
            }
            other => panic!("expected AssetPathMismatch, got {other:?}"),
        }
        let message = error.to_string();
        assert!(
            !message.contains(&media_a.to_string_lossy().to_string()),
            "the refusal must not carry the foreign path: {message}"
        );
        assert!(
            !message.contains(&dir_b.to_string_lossy().to_string()),
            "the refusal must not carry the assets dir path: {message}"
        );
    }

    /// A clip that names an asset this project does not know is refused with
    /// the asset id and the project id — the asset belongs to another
    /// project, and opening it here would be exactly the defect.
    #[test]
    fn an_asset_id_that_is_not_registered_in_the_active_project_is_refused() {
        let root = scope_test_root("unregistered-asset");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);

        // The clip names project A's asset; project B is the active one.
        let clip = clip_with_asset(
            "c1",
            Some("asset-a"),
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project_b, &project_b.clips["c1"], &dir_b)
            .expect_err("an asset from another project must be refused");
        match error {
            AssetResolutionError::AssetNotFoundInProject {
                clip_id,
                asset_id,
                project_id,
            } => {
                assert_eq!(clip_id, "c1");
                assert_eq!(asset_id, "asset-a");
                assert_eq!(project_id, "project-b");
            }
            other => panic!("expected AssetNotFoundInProject, got {other:?}"),
        }
    }

    /// A path that escapes the project's assets dir altogether is refused.
    #[test]
    fn a_path_escaping_the_project_assets_dir_is_refused() {
        let root = scope_test_root("escaping-path");
        let dir_b = project_assets_dir_for(&root, "project-b");

        // Outside every project: the read path must never become an arbitrary
        // file reader.
        let outside = root.join("outside.png");
        write_png(&outside, 4, 4, [255, 0, 0, 255]);

        let clip = clip_with_asset(
            "c1",
            None,
            &outside.to_string_lossy(),
            Some(&outside.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project_b, &project_b.clips["c1"], &dir_b)
            .expect_err("a path outside the assets dir must be refused");
        assert!(
            matches!(error, AssetResolutionError::AssetPathMismatch { .. }),
            "expected AssetPathMismatch, got {error:?}"
        );
    }

    /// THE WAVEFORM DEFECT. The webview asks for a clip's audio by the
    /// `nativePath` the clip stores. When that path points into another
    /// project, the old code quietly served "the same file NAME inside the
    /// current assets dir" — a file the mixer was not playing. The refusal
    /// must be explicit, and the same-named file must NOT be served.
    #[test]
    fn the_waveform_path_is_never_replaced_by_a_same_named_file_in_the_current_project() {
        let root = scope_test_root("waveform-scope");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.wav");
        std::fs::write(&media_a, b"RIFF").expect("write decoy");
        // The same name inside the active project: the substitution the old
        // code performed.
        let media_b = dir_b.join("clip.wav");
        std::fs::write(&media_b, b"RIFF-other").expect("write decoy");

        let clip = clip_with_asset(
            "c1",
            None,
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let error = resolve_waveform_asset_path(
            &project_b,
            &media_a.to_string_lossy(),
            &dir_b,
        )
        .expect_err("a waveform path from another project must be refused");
        match &error {
            AssetResolutionError::AssetPathMismatch { clip_id, path, .. } => {
                assert_eq!(clip_id, "c1", "the refusal must name the clip");
                assert_eq!(path, "clip.wav", "only the file NAME may travel");
            }
            other => panic!("expected AssetPathMismatch, got {other:?}"),
        }
        assert!(
            !error.to_string().contains(&media_b.to_string_lossy().to_string()),
            "the refusal must not point at the substituted file: {error}"
        );

        // And the file that DOES belong to this project is still readable.
        let inside = resolve_waveform_asset_path(&project_b, &media_b.to_string_lossy(), &dir_b)
            .expect("this project's own file must still resolve");
        assert_eq!(inside, media_b.canonicalize().expect("canonical"));
    }

    /// The provider path must not open another project's file either. The
    /// decoy is a real, decodable PNG, so a pass here cannot be an accident
    /// of the file being unreadable.
    #[test]
    fn a_clip_pointing_at_another_project_is_not_opened_by_the_provider_cache() {
        let root = scope_test_root("provider-scope");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);

        let clip = clip_with_asset(
            "c1",
            None,
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let cache = MediaProviderCache::new(dir_b.clone());
        let providers = cache.snapshot(&project_b);

        assert!(
            providers.is_empty(),
            "another project's file must not be opened: {:?}",
            providers.keys().collect::<Vec<_>>()
        );
        assert_eq!(cache.failed_count(), 1, "the refusal must be recorded once");
        let reason = cache
            .failure_reason(&media_a.to_string_lossy())
            .expect("the refusal must be attributable");
        assert!(
            reason.contains("project-b"),
            "the refusal must name the active project: {reason}"
        );
    }

    // ── F3 step 2 §C: linked waveform acceptance ──────────────────────

    fn f3_asset_with_mode(
        id: &str,
        path: &Path,
        kind: &str,
        mode: Option<octavius_core::model::StorageMode>,
    ) -> MediaAsset {
        let mut asset = media_asset(id, path);
        asset.kind = kind.to_string();
        asset.storage_mode = mode;
        asset
    }

    #[test]
    fn linked_video_waveform_resolves_by_canonical_match_only() {
        use octavius_core::model::StorageMode;

        let root = scope_test_root("f3-linked-waveform");
        let dir = project_assets_dir_for(&root, "project-b");
        let external = root.join("footage").join("linked.mp4");
        std::fs::create_dir_all(external.parent().unwrap()).unwrap();
        std::fs::write(&external, b"tiny-linked-video").unwrap();

        let asset = f3_asset_with_mode(
            "asset-linked",
            &external,
            "video",
            Some(StorageMode::Linked),
        );
        let project = project_with_assets("project-b", vec![asset], vec![]);

        // No asset id supplied (waveform bytes path): canonical match wins.
        let resolved = resolve_waveform_asset_path(
            &project,
            &external.to_string_lossy(),
            &dir,
        )
        .expect("registered Linked video must resolve for waveform");
        assert_eq!(resolved, external.canonicalize().unwrap());

        // With the correct asset id: still resolves.
        let resolved_for = resolve_waveform_asset_path_for(
            &project,
            &external.to_string_lossy(),
            &dir,
            Some("asset-linked"),
        )
        .expect("matching asset id must resolve");
        assert_eq!(resolved_for, external.canonicalize().unwrap());

        // With a DIFFERENT asset id: fail closed to containment -> refused.
        let error = resolve_waveform_asset_path_for(
            &project,
            &external.to_string_lossy(),
            &dir,
            Some("asset-other"),
        )
        .expect_err("mismatched asset id must not gain linked acceptance");
        assert!(matches!(error, AssetResolutionError::AssetPathMismatch { .. }));
    }

    #[test]
    fn unknown_and_non_video_modes_never_gain_external_waveform_access() {
        use octavius_core::model::StorageMode;

        let root = scope_test_root("f3-unknown-waveform");
        let dir = project_assets_dir_for(&root, "project-b");
        let external = root.join("footage").join("linked.mp4");
        std::fs::create_dir_all(external.parent().unwrap()).unwrap();
        std::fs::write(&external, b"tiny").unwrap();

        // Future mode preserved verbatim, but no external access.
        let future = f3_asset_with_mode(
            "asset-future",
            &external,
            "video",
            Some(StorageMode::Unknown("remote".to_string())),
        );
        let project = project_with_assets("project-b", vec![future], vec![]);
        let error = resolve_waveform_asset_path(&project, &external.to_string_lossy(), &dir)
            .expect_err("Unknown mode must refuse external paths");
        assert!(matches!(error, AssetResolutionError::AssetPathMismatch { .. }));

        // Linked storage exists only for video: a Linked audio asset whose
        // file sits outside must not be waved through.
        let audio = f3_asset_with_mode(
            "asset-audio",
            &external,
            "audio",
            Some(StorageMode::Linked),
        );
        let project = project_with_assets("project-b", vec![audio], vec![]);
        let error = resolve_waveform_asset_path(&project, &external.to_string_lossy(), &dir)
            .expect_err("Linked acceptance is video-only");
        assert!(matches!(error, AssetResolutionError::AssetPathMismatch { .. }));

        // Unresolved legacy (None) external: containment still refuses.
        let legacy = f3_asset_with_mode("asset-legacy", &external, "video", None);
        let project = project_with_assets("project-b", vec![legacy], vec![]);
        let error = resolve_waveform_asset_path(&project, &external.to_string_lossy(), &dir)
            .expect_err("unresolved external must refuse");
        assert!(matches!(error, AssetResolutionError::AssetPathMismatch { .. }));
    }

    #[test]
    fn linked_allow_list_keys_on_persisted_mode_not_size() {
        use octavius_core::model::StorageMode;

        let root = scope_test_root("f3-allow-list");
        let dir = project_assets_dir_for(&root, "project-b");
        // A SMALL external file: under the old size rule this lost access.
        let small_external = root.join("footage").join("small.mp4");
        std::fs::create_dir_all(small_external.parent().unwrap()).unwrap();
        std::fs::write(&small_external, b"tiny").unwrap();
        let managed_inside = dir.join("stored.mp4");
        std::fs::write(&managed_inside, b"managed").unwrap();

        let project = project_with_assets(
            "project-b",
            vec![
                f3_asset_with_mode("a-linked", &small_external, "video", Some(StorageMode::Linked)),
                f3_asset_with_mode("a-managed", &managed_inside, "video", Some(StorageMode::Managed)),
                f3_asset_with_mode(
                    "a-future",
                    &small_external,
                    "video",
                    Some(StorageMode::Unknown("remote".to_string())),
                ),
            ],
            vec![],
        );
        let allowed = crate::commands::media::linked_authorized_paths(&project);
        assert_eq!(
            allowed,
            vec![small_external.clone()],
            "only the persisted-Linked video path is authorized, regardless of size"
        );
    }