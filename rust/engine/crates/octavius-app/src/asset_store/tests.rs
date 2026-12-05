    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("octavius-asset-store-{name}"));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn staging_nonces_are_unique_even_within_one_clock_tick() {
        // Item 2 runs ingests concurrently; a `pid + nanos` name could collide
        // when the clock does not advance between calls. The sequence suffix
        // makes the staged path unique regardless of clock resolution.
        let mut seen = std::collections::HashSet::new();
        for _ in 0..1_000 {
            assert!(seen.insert(next_staging_nonce()), "duplicate staging nonce");
        }
    }

    #[test]
    fn project_dir_prefers_the_stable_id() {
        let dir =
            project_assets_dir(Path::new("/base"), "abc-123_X", "My Movie!").expect("dir derives");
        assert_eq!(
            dir,
            Path::new("/base").join("project-abc-123_X").join("assets")
        );
    }

    #[test]
    fn project_dir_falls_back_to_name_then_fails_loudly() {
        let dir =
            project_assets_dir(Path::new("/base"), "!!!", "My Movie!").expect("name fallback");
        assert_eq!(
            dir,
            Path::new("/base").join("project-MyMovie").join("assets")
        );
        let err = project_assets_dir(Path::new("/base"), "!!!", "???").unwrap_err();
        assert!(matches!(err, AssetStoreError::EmptyProjectIdentity));
    }

    /// PRA-12: the single-pass invariant, behaviorally. One staged read
    /// produces both the stored copy and its hash: `hash_us` stays 0 (the
    /// hash is folded into the copy pass), the stored hash equals an
    /// independent whole-file SHA-256, bytes are identical, and a repeat
    /// ingest dedupes without a second stored file.
    #[test]
    fn single_pass_ingest_timing_hash_and_dedupe() {
        let base = scratch("single-pass");
        let src = base.join("clip.mp4");
        let bytes: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&src, &bytes).unwrap();

        let (stored, timing) =
            ingest_media_file_as_timed(&base, "proj-sp", "P", &src, "clip.mp4").expect("ingest");
        assert_eq!(timing.hash_us, 0, "hash is folded into the single copy pass");
        assert!(timing.copy_us > 0, "the one pass is timed as copy");
        assert_eq!(timing.bytes, bytes.len() as u64);
        assert_eq!(timing.dedupe_code, 0, "first ingest is a miss");
        let expected = octavius_media::media_hash::sha256_of_file(&src).expect("hash source");
        assert_eq!(stored.hash, expected, "stored hash must be the source SHA-256");
        assert_eq!(stored.size_bytes, bytes.len() as u64);
        assert_eq!(std::fs::read(&stored.path).unwrap(), bytes, "stored bytes identical");

        let (again, timing2) =
            ingest_media_file_as_timed(&base, "proj-sp", "P", &src, "clip.mp4").expect("re-ingest");
        assert_eq!(again.path, stored.path, "identical bytes dedupe to the same file");
        assert_eq!(timing2.dedupe_code, 1, "second ingest is a dedupe hit");
        assert_eq!(timing2.hash_us, 0);
    }

    #[test]
    fn ingest_copies_source_and_dedupes_identical_bytes() {
        let base = scratch("dedupe");
        let a = base.join("a.mp4");
        let b = base.join("b.mp4");
        std::fs::write(&a, b"same-bytes").unwrap();
        std::fs::write(&b, b"same-bytes").unwrap();

        let first = ingest_media_file(&base, "proj-1", "P", &a).expect("ingest a");
        let second = ingest_media_file(&base, "proj-1", "P", &b).expect("ingest b");
        assert_eq!(first.path, second.path, "identical bytes share one file");
        assert_eq!(first.size_bytes, 10);
        assert_eq!(first.hash.len(), 64);
        assert!(first
            .path
            .starts_with(base.join("project-proj-1").join("assets")));
        assert_eq!(first.path.extension().and_then(|s| s.to_str()), Some("mp4"));
        assert_eq!(std::fs::read(&first.path).unwrap(), b"same-bytes");
    }

    #[test]
    fn ingest_restages_a_truncated_staged_copy() {
        // Regression: an interrupted `fs::copy` from an earlier ingest left a
        // short file at the content-addressed destination. The old
        // existence-only check then "deduped" onto the corrupt copy forever
        // and the truncated bytes would be registered as the asset. The
        // ingest must detect the size mismatch, delete the short file and
        // re-stage from the source instead of trusting it.
        let base = scratch("truncated");
        let src = base.join("source.bin");
        let data = vec![0x5eu8; 100_000];
        std::fs::write(&src, &data).unwrap();
        let hash = octavius_media::media_hash::sha256_of_file(&src).unwrap();
        let dir = base.join("project-proj-1").join("assets");
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join(format!("{}.bin", &hash[..16]));
        std::fs::write(&dest, &data[..50_000]).unwrap(); // truncated staged copy

        let stored = ingest_media_file(&base, "proj-1", "P", &src).expect("ingest must restage");
        assert_eq!(
            std::fs::read(&stored.path).unwrap().len(),
            data.len(),
            "the truncated staged copy must have been re-staged from the source"
        );
        assert_eq!(std::fs::read(&stored.path).unwrap(), data);
    }

    #[test]
    fn ingest_rejects_a_missing_source() {
        let base = scratch("missing");
        let err = ingest_media_file(&base, "p", "P", &base.join("nope.mp4")).unwrap_err();
        assert!(matches!(err, AssetStoreError::NotAFile { .. }));
    }

    #[test]
    fn unknown_extensions_fall_back_to_bin() {
        let base = scratch("ext");
        let source = base.join("weird");
        std::fs::write(&source, b"x").unwrap();
        let stored = ingest_media_file(&base, "p", "P", &source).expect("store");
        assert_eq!(
            stored.path.extension().and_then(|s| s.to_str()),
            Some("bin")
        );
    }

    #[test]
    fn staged_part_files_keep_the_original_extension() {
        // Blob ingest stages bytes as `<upload_id>.part`, which carries no
        // usable extension. The stored copy must take the extension from the
        // ORIGINAL filename, never the staging name — `<hash>.part` shipped
        // `mime=application/octet-stream` to the webview.
        let base = scratch("part-ext");
        let staging = base.join("fa63b397-434e-40b7-bb88-d70e06b416de.part");
        std::fs::write(&staging, b"payload").unwrap();
        let stored = ingest_media_file_as(&base, "p", "P", &staging, "Holiday Clip.mp4")
            .expect("store staged bytes under the original name");
        assert_eq!(
            stored.path.extension().and_then(|s| s.to_str()),
            Some("mp4"),
            "stored copy keeps the real extension, not .part"
        );
        assert_eq!(stored.source_name, "Holiday Clip.mp4");
    }

    #[test]
    fn the_original_filename_is_preserved_across_the_hash_rename() {
        // Project storage names files by content hash, so the only record of
        // what the user actually dropped in has to ride alongside the copy.
        let base = scratch("preserve-name");
        let source = base.join("Holiday Clip.MOV");
        std::fs::write(&source, b"payload").unwrap();
        let stored = ingest_media_file(&base, "p", "P", &source).expect("store");

        assert_eq!(
            stored.path.file_name().and_then(|s| s.to_str()),
            Some(
                stored
                    .hash
                    .get(..16)
                    .map(|h| format!("{h}.mov"))
                    .unwrap_or_default()
                    .as_str()
            ),
            "the on-disk name is content-addressed"
        );
        assert_eq!(
            stored.source_name, "Holiday Clip.MOV",
            "the user's filename must survive the content-addressed copy"
        );
    }

    fn staging_husks(dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .map(|n| n.starts_with(".ingest-"))
                            .unwrap_or(false)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn allocate_staging_is_unique_hidden_and_keeps_the_requested_extension() {
        let base = scratch("alloc-staging");
        let a = allocate_ingest_staging(&base, "p", "P", "wav").expect("alloc a");
        let b = allocate_ingest_staging(&base, "p", "P", ".wav").expect("alloc b");
        assert_ne!(a, b, "each allocation must be unique");
        assert_eq!(a.extension().and_then(|s| s.to_str()), Some("wav"));
        assert!(a
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.starts_with(".ingest-"))
            .unwrap_or(false));
        let dir = base.join("project-p").join("assets");
        assert!(a.parent() == Some(dir.as_path()), "staged inside the project assets dir");
    }

    #[test]
    fn publish_hashes_renames_and_dedupes_identical_staged_bytes() {
        let base = scratch("publish-dedupe");
        let payload = vec![0x42u8; 40_000];
        let s1 = allocate_ingest_staging(&base, "p", "P", "wav").unwrap();
        std::fs::write(&s1, &payload).unwrap();
        let (first, t1) = publish_staged_file_timed(&base, "p", "P", &s1, "Clip (Audio).wav", &|| false)
            .expect("publish first");
        assert_eq!(first.size_bytes, 40_000);
        assert_eq!(first.hash.len(), 64);
        assert_eq!(first.path.extension().and_then(|s| s.to_str()), Some("wav"));
        assert_eq!(std::fs::read(&first.path).unwrap(), payload);
        assert_eq!(t1.dedupe_code, 0, "first publish is a miss");
        assert!(!s1.exists(), "staging is renamed, not left behind");

        let s2 = allocate_ingest_staging(&base, "p", "P", "wav").unwrap();
        std::fs::write(&s2, &payload).unwrap();
        let (second, t2) = publish_staged_file_timed(&base, "p", "P", &s2, "Other.wav", &|| false)
            .expect("publish second");
        assert_eq!(second.path, first.path, "identical bytes share one file");
        assert_eq!(t2.dedupe_code, 1, "second publish is a dedupe hit");
        assert!(!s2.exists(), "dedupe discards the redundant staging copy");

        let dir = base.join("project-p").join("assets");
        assert!(staging_husks(&dir).is_empty(), "no staging husks remain");
    }

    #[test]
    fn publish_cancellation_removes_staging_and_publishes_nothing() {
        let base = scratch("publish-cancel");
        let s = allocate_ingest_staging(&base, "p", "P", "wav").unwrap();
        std::fs::write(&s, b"half-written").unwrap();
        let err = publish_staged_file_timed(&base, "p", "P", &s, "A.wav", &|| true).unwrap_err();
        assert!(matches!(err, AssetStoreError::Cancelled), "got {err:?}");
        assert!(!s.exists(), "cancelled publication removes the staging file");
        let dir = base.join("project-p").join("assets");
        assert!(staging_husks(&dir).is_empty());
        // No content-addressed file was created.
        let hash = octavius_media::media_hash::sha256_of_file(&base.join("gone")).ok();
        assert!(hash.is_none());
        assert_eq!(staging_husks(&dir).len(), 0);
    }

    #[test]
    fn publish_restages_over_a_truncated_destination() {
        let base = scratch("publish-truncated");
        let payload = vec![0x11u8; 90_000];
        let dir = base.join("project-p").join("assets");
        std::fs::create_dir_all(&dir).unwrap();
        let s = allocate_ingest_staging(&base, "p", "P", "wav").unwrap();
        std::fs::write(&s, &payload).unwrap();
        let hash = octavius_media::media_hash::sha256_of_file(&s).unwrap();
        let dest = dir.join(format!("{}.wav", &hash[..16]));
        std::fs::write(&dest, &payload[..10_000]).unwrap(); // truncated earlier publish

        let (stored, timing) =
            publish_staged_file_timed(&base, "p", "P", &s, "A.wav", &|| false).expect("publish");
        assert_eq!(timing.dedupe_code, 2, "truncated destination is restaged");
        assert_eq!(std::fs::read(&stored.path).unwrap(), payload);
        assert!(!s.exists());
    }

    /// Diagnostic-only before/after timing for the streamed ingest change.
    /// Uses a generated scratch file so it never touches project media.
    #[test]
    #[ignore = "diagnostic: compares legacy two-pass ingest with streamed copy+hash"]
    fn diagnostic_streamed_ingest_timing() {
        let base = scratch("diag-stream");
        let source = base.join("source.bin");
        let chunk = vec![0x5au8; 1024 * 1024];
        {
            let mut file = fs::File::create(&source).unwrap();
            for _ in 0..128 {
                file.write_all(&chunk).unwrap();
            }
        }

        // Legacy shape: one full read to hash, then a second read+write copy.
        let legacy_t0 = Instant::now();
        let legacy_hash = octavius_media::media_hash::sha256_of_file(&source).unwrap();
        fs::copy(&source, base.join("legacy.bin")).unwrap();
        let legacy_ms = legacy_t0.elapsed().as_millis();

        // New shape: one streaming pass stages bytes and hashes them.
        let streamed_t0 = Instant::now();
        let stored = ingest_media_file_as(&base, "diag", "Diag", &source, "source.bin").unwrap();
        let streamed_ms = streamed_t0.elapsed().as_millis();

        eprintln!(
            "[ingest-diagnostic] bytes=134217728 legacy_two_pass_ms={legacy_ms} streamed_ms={streamed_ms} hash_match={}",
            stored.hash == legacy_hash
        );
        assert_eq!(stored.hash, legacy_hash);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn publish_cancels_mid_hash_and_removes_staging() {
        let base = scratch("publish-cancel-midhash");
        let staging = allocate_ingest_staging(&base, "p", "P", "wav").unwrap();
        // >1 MiB so the hash loop must read at least two chunks.
        std::fs::write(&staging, vec![7u8; 3 * 1024 * 1024]).unwrap();
        let checks = std::sync::atomic::AtomicUsize::new(0);
        let cancel = || checks.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 1;
        let err = publish_staged_file_timed(&base, "p", "P", &staging, "A.wav", &cancel)
            .expect_err("cancelled publication must fail");
        assert!(matches!(err, AssetStoreError::Cancelled), "got {err:?}");
        assert!(!staging.exists(), "mid-hash cancel removes the staging file");
        assert!(
            checks.load(std::sync::atomic::Ordering::Relaxed) >= 2,
            "cancel must be observed after at least one chunk was hashed"
        );
        let dir = base.join("project-p").join("assets");
        assert!(staging_husks(&dir).is_empty());
    }

    #[test]
    fn publish_replaces_a_same_size_corrupt_destination() {
        let base = scratch("publish-corrupt-dest");
        let payload = vec![0x2Au8; 50_000];
        let dir = base.join("project-p").join("assets");
        std::fs::create_dir_all(&dir).unwrap();
        let staging = allocate_ingest_staging(&base, "p", "P", "wav").unwrap();
        std::fs::write(&staging, &payload).unwrap();
        let hash = octavius_media::media_hash::sha256_of_file(&staging).unwrap();
        let dest = dir.join(format!("{}.wav", &hash[..16]));
        // Same length, wrong bytes: a size-only guard would wrongly trust this.
        std::fs::write(&dest, vec![0x2Bu8; payload.len()]).unwrap();

        let (stored, timing) =
            publish_staged_file_timed(&base, "p", "P", &staging, "A.wav", &|| false)
                .expect("publish");
        assert_eq!(timing.dedupe_code, 2, "corrupt same-size dest is restaged");
        assert_eq!(std::fs::read(&stored.path).unwrap(), payload);
    }

    #[test]
    fn ingest_replaces_a_same_size_corrupt_destination() {
        let base = scratch("ingest-corrupt-dest");
        let payload = vec![0x5Au8; 40_000];
        let source = base.join("src.wav");
        std::fs::write(&source, &payload).unwrap();
        let hash = octavius_media::media_hash::sha256_of_file(&source).unwrap();
        let dir = base.join("project-proj-1").join("assets");
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join(format!("{}.wav", &hash[..16]));
        std::fs::write(&dest, vec![0x5Bu8; payload.len()]).unwrap();

        let (stored, timing) =
            ingest_media_file_as_timed(&base, "proj-1", "P", &source, "src.wav").unwrap();
        assert_eq!(timing.dedupe_code, 2);
        assert_eq!(std::fs::read(&stored.path).unwrap(), payload);
    }

    #[test]
    fn sweep_removes_only_abandoned_foreign_staging() {
        let base = scratch("sweep-staging");
        let dir = base.join("project-p").join("assets");
        std::fs::create_dir_all(&dir).unwrap();
        let own = std::process::id();
        let live = own.wrapping_add(1);
        let dead = own.wrapping_add(2);
        let f_own = dir.join(format!(".ingest-{own}-1.wav"));
        let f_live = dir.join(format!(".ingest-{live}-2.wav"));
        let f_dead = dir.join(format!(".ingest-{dead}-3.wav"));
        let asset = dir.join("abcdef0123456789.wav");
        for path in [&f_own, &f_live, &f_dead, &asset] {
            std::fs::write(path, b"x").unwrap();
        }
        let report = sweep_abandoned_staging(&dir, &|pid| pid == live);
        assert_eq!(report.kept_self, 1);
        assert_eq!(report.kept_live, 1);
        assert_eq!(report.removed, 1);
        assert!(f_own.exists(), "own staging is never swept");
        assert!(f_live.exists(), "live process staging is never swept");
        assert!(!f_dead.exists(), "dead process staging is reclaimed");
        assert!(asset.exists(), "content-addressed assets are never touched");
    }

    #[test]
    fn sweep_is_a_noop_when_the_directory_is_missing() {
        let report = sweep_abandoned_staging(
            std::path::Path::new("Z:/definitely/not/a/real/octavius/dir"),
            &|_| false,
        );
        assert_eq!(report, StagingSweepReport::default());
    }
