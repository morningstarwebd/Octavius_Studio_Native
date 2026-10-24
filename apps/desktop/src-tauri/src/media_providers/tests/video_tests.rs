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


    /// Pin the "fail loudly, never skip" rule itself, in both directions.
    #[test]
    #[should_panic(expected = "ffmpeg is required")]
    fn a_missing_ffmpeg_fails_loudly_instead_of_skipping() {
        assert_ffmpeg_present(None);
    }

    /// The negative control: a present ffmpeg must NOT trip the guard. Without
    /// this, the test above would still pass if `assert_ffmpeg_present` panicked
    /// unconditionally.
    #[test]
    fn a_present_ffmpeg_does_not_panic() {
        assert_ffmpeg_present(Some("ffmpeg".to_string()));
    }

    /// PROJECT SCOPE ↔ CURSOR IDENTITY: the same relative `src` in two
    /// projects names two different files, so after `set_assets_dir` the
    /// cache must rebuild base-dependent cursors — never keep serving the
    /// previous project's pixels for this project's clip, and never let a
    /// failure recorded under the previous base poison the new one.
    #[test]
    fn project_switch_rebuilds_relative_src_cursors_against_the_new_base() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir_a = fixture
            .parent()
            .expect("fixture has a parent dir")
            .to_path_buf();

        // Base B: the SAME relative name, undecodable content. If the stale
        // cursor survived the switch, the next snapshot would silently keep
        // resolving to A's file instead of surfacing B's broken one.
        let dir_b = std::env::temp_dir().join(format!(
            "octavius-scope-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir_b).expect("create project B assets dir");
        std::fs::write(dir_b.join(VIDEO_SRC), "not a real video file").expect("write decoy");

        let project = media_project_with_src(VIDEO_SRC, "video", FIXTURE_W, FIXTURE_H);
        let cache = MediaProviderCache::new(dir_a.clone());
        let providers_a = cache.snapshot(&project);
        let key = ner_evaluation::provider_key_for(VIDEO_SRC, "c1");
        assert!(
            providers_a.contains_key(&key),
            "project A must open its own file; failure: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );

        // Switch scopes: the relative src now names project B's file.
        cache.set_assets_dir(dir_b.clone());
        let providers_b = cache.snapshot(&project);
        assert!(
            !providers_b.contains_key(&key),
            "a stale cursor must not survive the project switch"
        );
        assert_eq!(
            cache.failed_count(),
            1,
            "project B's decoy file must be the recorded failure"
        );
        assert!(
            cache.failure_reason(VIDEO_SRC).is_some(),
            "the failure must be attributable to the CURRENT base"
        );

        // And switch back: the failure was bound to B's base, so it must not
        // poison project A; the cursor reopens against A's directory.
        cache.set_assets_dir(dir_a);
        let providers_a2 = cache.snapshot(&project);
        assert!(
            providers_a2.contains_key(&key),
            "failed-under-B must not condemn the file under A; reason: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );
        assert_eq!(cache.failed_count(), 0);

        std::fs::remove_dir_all(&dir_b).ok();
    }

    /// The absolute-path counterpart: a base-independent src names the same
    /// file under any project scope, so its cursor must survive a project
    /// switch without being rebuilt.
    #[test]
    fn base_independent_sources_survive_a_project_switch() {
        require_ffmpeg();
        let fixture = video_fixture();
        let abs_src = fixture.to_string_lossy().to_string();
        let project = media_project_with_src(&abs_src, "video", FIXTURE_W, FIXTURE_H);

        // Base A: an unrelated (typically nonexistent) directory; the src is
        // absolute, so the base is irrelevant.
        let cache = MediaProviderCache::new(std::env::temp_dir());
        let providers = cache.snapshot(&project);
        let key = ner_evaluation::provider_key_for(&abs_src, "c1");
        assert!(
            providers.contains_key(&key),
            "absolute src must open; failure: {:?}",
            cache.failure_reason(&abs_src)
        );
        let cursor_count_before = cache.provider_count();

        // Repoint the base: the absolute source must keep its cursor.
        cache.set_assets_dir(temp_dir_b_for_scope_test());
        let providers_b = cache.snapshot(&project);
        assert!(
            providers_b.contains_key(&key),
            "base-independent source must survive the switch"
        );
        assert_eq!(
            cache.provider_count(),
            cursor_count_before,
            "no rebuild for a source the base does not affect"
        );
    }

    /// Track 1's reported defect was that a native-imported asset showed no
    /// usable metadata. For video that metadata comes from the provider, so pin
    /// all three values against the fixture's *real* ones — a zero or garbage
    /// duration is what made the clip unusable on the timeline.
    #[test]
    fn a_real_video_source_reports_its_own_dimensions_duration_and_fps() {
        let (_project, providers) = open_fixture();
        let provider = providers
            .get(&ner_evaluation::provider_key_for(VIDEO_SRC, "c1"))
            .expect("keyed by the clip's provider_key");

        assert_eq!(provider.dimensions(), (FIXTURE_W, FIXTURE_H));

        let duration = provider.duration_ms();
        assert!(
            (duration - FIXTURE_MS).abs() < 150.0,
            "duration must be the file's real ~{FIXTURE_MS}ms, got {duration:.1} — \
             a zero/absent duration is the 'no usable duration' import defect"
        );

        let fps = provider.fps();
        assert!(
            (fps - FIXTURE_FPS).abs() < 1.5,
            "fps must be the file's real ~{FIXTURE_FPS}, got {fps:.2}"
        );
    }

    /// STAGE 2 ↔ STAGE 3 CONTRACT: the probe's reported geometry must equal
    /// the decoder's output geometry for the same file.
    ///
    /// The probe reports *display* dimensions (rotation-compensated), and the
    /// decoder relies on ffmpeg's default autorotate to emit display-oriented
    /// pixels — no `-noautorotate` anywhere in the decode spawns, and none
    /// must be added. If either side drifts (probe reports coded dims, or a
    /// decode flag disables rotation), portrait footage renders sideways or
    /// stretched, and this is the test that names the seam.
    #[test]
    fn probe_geometry_matches_decoder_output_geometry() {
        require_ffmpeg();
        let fixture = video_fixture();
        assert!(
            fixture.is_file(),
            "video fixture missing: {}",
            fixture.display()
        );

        let probe = octavius_media::media_probe::probe_file(&fixture)
            .expect("the committed fixture must probe cleanly");
        let (_project, providers) = open_fixture();
        let provider = providers
            .get(&ner_evaluation::provider_key_for(VIDEO_SRC, "c1"))
            .expect("keyed by the clip's provider_key");

        assert_eq!(
            (probe.width, probe.height),
            (Some(FIXTURE_W), Some(FIXTURE_H)),
            "probe must report the display geometry"
        );
        assert_eq!(
            provider.dimensions(),
            (probe.width.unwrap(), probe.height.unwrap()),
            "decoder output dims must equal probe display dims — a mismatch \
             means rotation (or scaling) is applied on one side only"
        );
    }

    /// END-TO-END, for VIDEO: a video file on disk must reach the rendered frame.
    ///
    /// This is the decisive regression test for the black-program-monitor defect
    /// as the user actually hit it — with a *video* clip, not an image. Same
    /// shape as the image test: render the identical project twice, once with
    /// the provider cache and once with an empty map (the old
    /// `render_monitor` behaviour), and assert the pixels differ. If both
    /// renders ever come out identical, the provider has stopped reaching the
    /// renderer and this fails.
    #[test]
    fn a_real_video_file_reaches_the_rendered_frame() {
        let (project, providers) = open_fixture();

        let render = |map: &HashMap<String, Provider>| {
            octavius_playback::scene::render_monitor_with_providers(
                &project, 500.0, FIXTURE_W, FIXTURE_H, map,
            )
            .expect("render")
        };

        let rendered = render(&providers);
        let bare = render(&HashMap::new());

        assert_eq!((rendered.width, rendered.height), (FIXTURE_W, FIXTURE_H));
        assert_eq!(rendered.rgba.len(), (FIXTURE_W * FIXTURE_H * 4) as usize);

        let with = mean_luma(&rendered.rgba);
        let without = mean_luma(&bare.rgba);

        assert!(
            with > 60.0,
            "the decoded video must paint the frame (mean luma {with:.1}); a \
             near-zero value means the provider never reached the renderer"
        );
        assert!(
            without < 20.0,
            "the provider-less render must stay on the black background (mean \
             luma {without:.1}) — otherwise this test cannot detect the bug"
        );
        assert!(
            with > without + 40.0,
            "the two renders must differ: with={with:.1} without={without:.1}"
        );
    }

    /// A provider that ignored its time argument would return the same frame
    /// forever: playback would look frozen and every seek would land on frame 0.
    /// The fixture's content genuinely changes over its 2 seconds, so requiring
    /// the two renders to differ proves `get_frame(t)` honours `t`.
    #[test]
    fn a_video_provider_seeks_to_the_requested_time() {
        let (project, providers) = open_fixture();

        let render = |time_ms: f64| {
            octavius_playback::scene::render_monitor_with_providers(
                &project, time_ms, FIXTURE_W, FIXTURE_H, &providers,
            )
            .expect("render")
        };

        let early = render(100.0);
        let late = render(1500.0);

        // Count differing PIXELS, not mean brightness: the fixture's mean luma is
        // nearly constant (~125) across the whole clip while its content moves,
        // so a mean-based assertion would be blind to a frozen frame.
        let pixels = (FIXTURE_W * FIXTURE_H) as usize;
        let differing = early
            .rgba
            .chunks_exact(4)
            .zip(late.rgba.chunks_exact(4))
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 16))
            .count();

        assert!(
            differing * 100 >= pixels * 2,
            "frames at 100ms and 1500ms must differ: only {differing} of {pixels} \
             pixels changed. Identical frames mean get_frame ignored its time \
             argument and always returned the same frame — playback would appear \
             frozen and every seek would land on the first frame."
        );
    }

    /// THE M1 CHAIN, END TO END — the one seam that had no test at all.
    ///
    /// `octavius-media::source.rs` proves an asset-protocol URL decodes to its
    /// file. This module's other tests prove a *relative* `src` reaches the
    /// rendered frame. **Neither exercises what a native import actually writes
    /// into `details.src`** — `nativeFileUrl` produces
    /// `http://asset.localhost/<percent-encoded absolute path>` — so the whole
    /// M1 -> native-preview chain could be broken at exactly that seam while
    /// every existing test stayed green. That is the shape the user reported:
    /// "native import succeeded" and "the native renderer can use the imported
    /// asset" are different claims, and only the first was ever proven.
    ///
    /// The assets dir is deliberately a directory that does NOT hold the
    /// fixture: an absolute asset URL must resolve without it, and pointing it
    /// somewhere useless makes a relative-path fallback impossible, so a pass
    /// here cannot be an accident of the CWD.
    #[test]
    fn a_native_import_asset_url_reaches_the_rendered_frame() {
        require_ffmpeg();
        let fixture = video_fixture();
        assert!(
            fixture.is_file(),
            "video fixture missing: {}",
            fixture.display()
        );

        let src = tauri_asset_url(&fixture);
        let project = media_project_with_src(&src, "video", FIXTURE_W, FIXTURE_H);
        let cache = MediaProviderCache::new(PathBuf::from("Z:/not-the-assets-dir"));
        let providers = cache.snapshot(&project);

        let key = ner_evaluation::provider_key_for(&src, "c1");
        assert!(
            providers.contains_key(&key),
            "the natively-imported asset URL must open a provider. Recorded \
             failure: {:?}\nsrc = {src}",
            cache.failure_reason(&src)
        );
        assert!(
            cache.unresolved_sources().is_empty(),
            "a resolvable import must not be reported as missing media"
        );

        let rendered = octavius_playback::scene::render_monitor_with_providers(
            &project, 500.0, FIXTURE_W, FIXTURE_H, &providers,
        )
        .expect("render");

        let with = mean_luma(&rendered.rgba);
        assert!(
            with > 60.0,
            "the imported asset must paint the frame (mean luma {with:.1}). A \
             near-zero value means the asset URL resolved to nothing and the \
             monitor is black — the reported 'native import works but native \
             preview is black' defect."
        );

        // And it must be the SAME pixels as the plain-path form of the same
        // file: two interpretations of one `src` that disagree is the drift
        // `resolve_media_source` exists to prevent.
        let by_path =
            media_project_with_src(&fixture.to_string_lossy(), "video", FIXTURE_W, FIXTURE_H);
        let path_cache = MediaProviderCache::new(PathBuf::from("Z:/not-the-assets-dir"));
        let path_providers = path_cache.snapshot(&by_path);
        let by_path_rendered = octavius_playback::scene::render_monitor_with_providers(
            &by_path,
            500.0,
            FIXTURE_W,
            FIXTURE_H,
            &path_providers,
        )
        .expect("render");

        let differing = rendered
            .rgba
            .chunks_exact(4)
            .zip(by_path_rendered.rgba.chunks_exact(4))
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 8))
            .count();
        let pixels = (FIXTURE_W * FIXTURE_H) as usize;
        assert!(
            differing * 100 <= pixels * 2,
            "the asset URL and the plain path must resolve to the SAME file: \
             {differing} of {pixels} pixels differ, which means they decoded \
             different content"
        );
    }