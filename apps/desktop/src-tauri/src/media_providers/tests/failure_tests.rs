use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use octavius_core::model::{
    Clip, ClipType, MediaAsset, Project, Transition, TransitionAlignment, TransitionEasing,
    TransitionHandles, TransitionPlacement,
};
use parking_lot::Mutex;
use crate::media_providers::*;
use super::fixtures::*;


    /// The cache must ask for exactly the sources the project references —
    /// video and image clips, deduplicated, with audio, text, shape and colour
    /// matte excluded (none of the latter can consume a provider).
    #[test]
    fn required_sources_selects_media_clips_only_and_deduplicates() {
        let project = project_with(vec![
            clip_with_src("v1", "video", Some("a.mp4")),
            clip_with_src("v2", "video", Some("a.mp4")),
            clip_with_src("i1", "image", Some("b.png")),
            clip_with_src("a1", "audio", Some("c.mp3")),
            clip_with_src("t1", "text", Some("ignored")),
            clip_with_src("v3", "video", None),
            clip_with_src("v4", "video", Some("   ")),
            // A `src` on a procedural clip must NOT be opened: the renderer
            // never looks a provider up for these, so opening one would spawn
            // ffmpeg and log a failure for a clip that was never broken.
            clip_with_src("s1", "shape", Some("not-a-file.svg")),
            clip_with_src("m1", "colormatte", Some("not-a-file.png")),
        ]);

        let mut sources: Vec<String> = required_sources(&project).into_iter().collect();
        sources.sort();
        assert_eq!(sources, vec!["a.mp4".to_string(), "b.png".to_string()]);
    }

    /// GStreamer is the exclusive preview video decoder. A failed GStreamer
    /// open must produce a typed error and must NEVER call an FFmpeg video
    /// opener — no silent fallback, not even on plugin/init failure.
    #[test]
    fn gstreamer_failure_never_invokes_ffmpeg_video_opener() {
        let calls = Arc::new(AtomicUsize::new(0));
        let probe = Arc::clone(&calls);
        let outcome = open_provider_with_timeout_with_openers(
            &video_fixture(),
            Duration::from_millis(50),
            "c1",
            ner_decoder::preview_decode_config(),
            |_, _| Err("GStreamer init failed: plugin missing".to_string()),
            move |_, _| {
                probe.fetch_add(1, Ordering::SeqCst);
                panic!("FFmpeg video opener must never be called in the preview path");
            },
        );
        assert!(
            matches!(
                outcome,
                Err(AssetResolutionError::GStreamerUnavailable { .. })
            ),
            "a GStreamer failure must be typed, not silently replaced"
        );
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "the FFmpeg video opener must not be invoked on GStreamer failure"
        );
    }

    /// A source that cannot be resolved is recorded once and reported — never
    /// retried per frame, and never silently replaced.
    #[test]
    fn unresolvable_source_is_recorded_once_and_not_retried() {
        let cache = MediaProviderCache::new(PathBuf::from("."));
        let project = project_with(vec![clip_with_src("v1", "video", Some("gone.mp4"))]);

        let first = cache.snapshot(&project);
        assert!(
            first.is_empty(),
            "nothing to render for an unresolvable source"
        );
        assert_eq!(cache.failed_count(), 1);
        assert!(cache.failure_reason("gone.mp4").is_some());

        // Second call must not re-attempt (no second ffmpeg spawn).
        let second = cache.snapshot(&project);
        assert!(second.is_empty());
        assert_eq!(cache.failed_count(), 1);
    }

    /// A video file ffmpeg cannot probe (corrupt bytes, hung-transport
    /// stand-in) is recorded once and reported as skipped — the same
    /// `Err → failed map → unresolved_sources` path a probe/decode timeout
    /// takes. The frame renders without the clip instead of hanging the
    /// caller, and the failure is never retried per frame.
    #[test]
    fn corrupt_video_is_recorded_once_and_reported_skipped() {
        require_ffmpeg();
        let dir = std::env::temp_dir().join("octavius-preview-corrupt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("bad.mp4"), b"not a video file at all").unwrap();

        let cache = MediaProviderCache::new(dir);
        let project = project_with(vec![clip_with_src("v1", "video", Some("bad.mp4"))]);

        let providers = cache.snapshot(&project);
        assert!(providers.is_empty(), "nothing decodable to provide");
        assert_eq!(cache.failed_count(), 1);
        assert!(cache.failure_reason("bad.mp4").is_some());
        assert_eq!(
            cache.unresolved_sources(),
            vec!["bad.mp4".to_string()],
            "the frame must be able to say which clip is missing from it"
        );

        // A second snapshot must reuse the recorded failure, not respawn ffmpeg.
        assert!(cache.snapshot(&project).is_empty());
        assert_eq!(cache.failed_count(), 1);
    }

    /// An expired snapshot deadline skips unattempted sources WITHOUT
    /// poisoning the failure map: the deadline is transient, so the next
    /// snapshot with a live budget retries the source normally.
    #[test]
    fn snapshot_with_expired_deadline_skips_without_poisoning_failures() {
        let cache = MediaProviderCache::new(PathBuf::from("."));
        let project = project_with(vec![clip_with_src("v1", "video", Some("gone.mp4"))]);

        // `Instant::now()` is already past by the time the loop checks it:
        // no open is ever attempted, so no ffmpeg spawns here at all.
        let outcome = cache.snapshot_with_deadline(&project, Instant::now());
        assert_eq!(outcome.timed_out_sources(), &["gone.mp4".to_string()]);
        assert_eq!(
            cache.failed_count(),
            0,
            "deadline-skipped sources must not be recorded as failed"
        );
        assert!(outcome.providers().is_empty());

        // A later snapshot with a live budget attempts the source for real
        // (and records the genuine resolution failure for THIS project).
        let retry = cache.snapshot(&project);
        assert!(retry.is_empty());
        assert_eq!(cache.failed_count(), 1);
    }

    /// The `blob:` case is the one that made the web-imported clip go black:
    /// it must be reported as unresolvable, not guessed at.
    #[test]
    fn blob_source_is_reported_as_unresolvable() {
        let cache = MediaProviderCache::new(PathBuf::from("."));
        let project = project_with(vec![clip_with_src(
            "v1",
            "video",
            Some("blob:http://localhost/abc"),
        )]);

        assert!(cache.snapshot(&project).is_empty());
        assert_eq!(cache.failed_count(), 1);
        assert!(cache
            .failure_reason("blob:http://localhost/abc")
            .expect("reason recorded")
            .contains("readable file"));
    }

    /// A rendered frame must be able to say WHICH clips are missing from it.
    ///
    /// `blob:` is the live case: the old web-import path produces it, Rust cannot
    /// resolve it, the monitor goes black — and without this the diagnostic would
    /// report the frame as plain `native`, because a native frame genuinely was
    /// produced. The user sees black and is told it worked.
    #[test]
    fn unresolved_sources_reports_what_the_frame_is_missing() {
        let dir = std::env::temp_dir().join("octavius-preview-unresolved");
        std::fs::create_dir_all(&dir).unwrap();
        write_png(&dir.join("ok.png"), 4, 4, [0, 255, 0, 255]);

        let cache = MediaProviderCache::new(dir);
        let project = project_with(vec![
            clip_with_src("v1", "video", Some("blob:http://localhost/abc")),
            clip_with_src("v2", "video", Some("gone.mp4")),
            clip_with_src("i1", "image", Some("ok.png")),
        ]);

        cache.snapshot(&project);

        // Sorted, and only what actually failed — the resolvable image must not
        // be listed, or the readout would cry wolf on a working project.
        assert_eq!(
            cache.unresolved_sources(),
            vec![
                "blob:http://localhost/abc".to_string(),
                "gone.mp4".to_string()
            ]
        );

        // A project that needs nothing unresolvable reports nothing: the failure
        // map is pruned to the live project by `snapshot`.
        let clean = project_with(vec![clip_with_src("i1", "image", Some("ok.png"))]);
        cache.snapshot(&clean);
        assert!(
            cache.unresolved_sources().is_empty(),
            "a fully decodable project must not report missing media"
        );
    }

    /// Providers for sources the project dropped must be evicted, so the cache
    /// tracks the live project rather than growing without bound.
    #[test]
    fn removing_a_clip_evicts_its_provider_and_failure() {
        let cache = MediaProviderCache::new(PathBuf::from("."));
        let with_clip = project_with(vec![clip_with_src("v1", "video", Some("gone.mp4"))]);
        cache.snapshot(&with_clip);
        assert_eq!(cache.failed_count(), 1);

        let without = project_with(vec![]);
        cache.snapshot(&without);
        assert_eq!(cache.failed_count(), 0, "stale failure must be forgotten");
        assert_eq!(cache.provider_count(), 0);
    }

    /// A real, decodable file must produce a live provider — the whole point.
    /// Uses a PNG so the test needs no ffmpeg binary.
    #[test]
    fn a_real_image_source_produces_a_live_provider() {
        let dir = std::env::temp_dir().join("octavius-preview-provider");
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("frame.png");
        write_png(&png, 4, 4, [255, 0, 0, 255]);

        let cache = MediaProviderCache::new(dir.clone());
        let project = project_with(vec![clip_with_src("i1", "image", Some("frame.png"))]);

        let providers = cache.snapshot(&project);
        assert_eq!(
            cache.provider_count(),
            1,
            "the image must open exactly one cursor"
        );
        assert_eq!(cache.failed_count(), 0);
        let provider = providers
            .get(&ner_evaluation::provider_key_for("frame.png", "i1"))
            .expect("keyed by the clip's provider_key");
        assert_eq!(provider.dimensions(), (4, 4));
    }

    /// END-TO-END: a file on disk must reach the rendered frame.
    ///
    /// This is the regression test for the black-program-monitor defect. It
    /// renders the *same* project twice — once with the provider cache, once
    /// with an empty provider map — and asserts the pixels differ. The second
    /// render is the old behaviour (`render_monitor`'s hardcoded empty map), so
    /// this test fails against the code that produced the bug: if it ever
    /// passes with both renders identical, the provider is no longer reaching
    /// the renderer.
    ///
    /// The canvas is shrunk to the image's own size so the clip covers the
    /// frame exactly. A small image in the default 1080x1920 canvas would be
    /// sub-pixel once the frame is downscaled, and the test would then be
    /// measuring the scale, not the provider.
    #[test]
    fn a_real_file_reaches_the_rendered_frame() {
        const SIDE: u32 = 32;

        let dir = std::env::temp_dir().join("octavius-preview-render");
        std::fs::create_dir_all(&dir).unwrap();
        write_png(&dir.join("solid-red.png"), SIDE, SIDE, [255, 0, 0, 255]);

        let project = media_project_with_src("solid-red.png", "image", SIDE, SIDE);

        // 1) WITH providers — the fixed path.
        let cache = MediaProviderCache::new(dir.clone());
        let providers = cache.snapshot(&project);
        assert_eq!(cache.provider_count(), 1, "the file must open");
        let rendered = octavius_playback::scene::render_monitor_with_providers(
            &project, 500.0, SIDE, SIDE, &providers,
        )
        .expect("render");

        // 2) WITHOUT providers — the old, broken behaviour.
        let bare = octavius_playback::scene::render_monitor_with_providers(
            &project,
            500.0,
            SIDE,
            SIDE,
            &HashMap::new(),
        )
        .expect("render");

        assert_eq!((rendered.width, rendered.height), (SIDE, SIDE));
        assert_eq!(rendered.rgba.len(), (SIDE * SIDE * 4) as usize);

        // Mean red over the whole frame. Deliberately typed on `&[u8]` so this
        // test does not need `ner-renderer` as a direct dependency just to name
        // the frame type.
        let mean_red = |rgba: &[u8]| -> f64 {
            rgba.chunks_exact(4).map(|px| px[0] as f64).sum::<f64>() / (rgba.len() / 4) as f64
        };

        let with = mean_red(&rendered.rgba);
        let without = mean_red(&bare.rgba);

        assert!(
            with > 200.0,
            "the decoded image must paint the frame (mean red {with:.1}); \
             a low value means the provider never reached the renderer"
        );
        assert!(
            without < 50.0,
            "the provider-less render must stay on the black background \
             (mean red {without:.1}) — otherwise this test cannot detect the bug"
        );
        assert!(
            with > without + 150.0,
            "the two renders must differ: with={with:.1} without={without:.1}"
        );
    }

    /// WP4.4: a transient open failure must not suppress the source forever.
    /// The failure is recorded with backoff; a later snapshot after the
    /// backoff retries and recovers once the underlying file is valid,
    /// clearing the failure record. Before the backoff elapses the recorded
    /// failure is still honoured (no per-frame respawn).
    #[test]
    fn transient_failure_recovers_after_backoff() {
        require_ffmpeg();
        let dir = std::env::temp_dir().join("octavius-preview-recovery");
        std::fs::create_dir_all(&dir).unwrap();
        let media_path = dir.join("recover.mp4");
        std::fs::write(&media_path, b"not a video file at all").unwrap();

        let cache = MediaProviderCache::new(dir.clone());
        let project = project_with(vec![clip_with_src("v1", "video", Some("recover.mp4"))]);

        // First snapshot: corrupt bytes fail the probe and are recorded.
        assert!(cache.snapshot(&project).is_empty());
        assert_eq!(cache.failed_count(), 1);

        // Replace the corrupt file with a valid clip WITHOUT waiting: the
        // backoff has not elapsed, so the recorded failure still suppresses
        // a retry (bounded respawn, not per-frame).
        let ffmpeg_path = ner_decoder::find_ffmpeg().expect("ffmpeg present (require_ffmpeg)");
        let ffmpeg = std::process::Command::new(ffmpeg_path)
            .args([
                "-y", "-f", "lavfi", "-i", "color=c=red:s=64x64:d=1",
                "-pix_fmt", "yuv420p",
            ])
            .arg(&media_path)
            .output()
            .expect("ffmpeg spawn for recovery fixture");
        assert!(ffmpeg.status.success(), "ffmpeg fixture generation failed");
        assert!(
            cache.snapshot(&project).is_empty(),
            "backoff must suppress an immediate retry"
        );
        assert_eq!(cache.failed_count(), 1);

        // After the first backoff slice the source is retried and recovers.
        std::thread::sleep(Duration::from_millis(1_150));
        let providers = cache.snapshot(&project);
        assert!(
            !providers.is_empty(),
            "transient failure must recover after backoff, unresolved={:?}",
            cache.unresolved_sources()
        );
        assert_eq!(cache.failed_count(), 0, "recovery clears the failure record");
    }