# Full-suite post-change attempts — octavius-playback (`--features audio-device`)

After the Transit removal + cpal relocation commit `0ce17d349fd7cfddb7dd56130178859d8ad7d155`, the complete 253-test `octavius-playback` lib suite could not be completed on this 8 GB host because the test process hit host memory exhaustion:

1. Default 8 test threads, concurrent with the editor test suite: `memory allocation of 8294400 bytes failed`, process exit `0xc0000409` (`STATUS_STACK_BUFFER_OVERRUN`) after 265 test-result lines; observed failures were the same pre-existing ones as baseline.
2. Default 8 test threads alone: same allocator abort near the end of the run.
3. `RUST_TEST_THREADS=4` alone: same allocator abort earlier (186 test-result lines).
4. `RUST_TEST_THREADS=1`: stopped manually after ~1 minute of a multi-hour serial run (long real-time audio tests); partial log in `engine_playback_test_after_serial_partial.log`.

The abort is an allocator failure in the test binary, not a test assertion or product panic. The audio-focused subset run (`--lib audio -- --test-threads=4`) completed: 94 run, 89 passed, 4 failed (identical names to the 4 audio failures in the baseline's 10), 1 ignored, 535.63 s — see `engine_playback_test_after_audio.log`.

Baseline full-suite result before any edit: 253 tests, 242 passed, 10 failed, 1 ignored, 626.72 s (`engine_playback_test_before.log`).
