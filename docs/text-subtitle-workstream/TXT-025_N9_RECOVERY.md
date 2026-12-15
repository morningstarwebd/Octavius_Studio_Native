# TXT-025 — N9 certification recovery (provenance-traced correction)

## Reproduction (changed failure mode)
At frozen identity `965a3b89dd85` the certification test failed at
`certification_export_test.rs:374` ("clip-title @ 1: no dynamic state") —
**before** the manifest hash verify that failed in TXT-018. Cause:
TXT-024's single-producer gate skips `evaluate_dynamic` for
gallery-consumed clip-title, so the L2 `dyn_at` assertions (Producer-B
container_opacity) panic. The TXT-018 hash mismatch lay underneath.

## Provenance (all three questions answered independently)
1. **Manifest vs committed files:** all 9 manifest entries match the
   committed fixture files byte-exact (sha256+bytes compared directly).
   Manifest commit `82784e148` (2026-10-26) touched ONLY the final.mp4
   entry. `project.snapshot.json` blob unchanged since 2026-09-14.
2. **Verify semantics:** verify mode hashes **produced** bytes
   (`ev.snapshot_json` = round-tripped `make_snapshot()`,
   :405-407,554-573), never the committed snapshot file. Direction
   corrected from TXT-018 notes: manifest holds `1e6077…` (= committed
   snapshot file), produced bytes hash `0f01c8ee…`. No EOL/BOM/trailing
   variant of the committed file hashes to `0f01c8…`.
3. **Drift attribution** (WRITE-mode regeneration vs preserved backup,
   `TXT-025-fixture-diff.json` + pixel/ffprobe checks):
   - `project.snapshot.json`: +4 fields only (`master_volume`,
     `tracks[].solo`×3) — ExportSnapshot schema evolution since Sep 2026.
   - `canonical-eval.json`: clip-title `dynamic` → null ×3 frames — TXT-024 gate.
   - `forensic-trace.json`: renderedLuma at frames 8/19 only.
   - `native/frame-000.png`: **byte-identical** (settled anchor).
     Frames 008/019: pixel changes confined to title bbox
     (x238–401, y1–50; 2.2%/2.7% of pixels) — animated-title semantics
     (single-fold + cumulative engine changes since fixture generation).
   - `final.mp4`: same h264 640×360, 0.6667s duration; re-encode of the
     changed frames (24570 vs 27247 bytes).
   - `capability-report.json`, `gallery-golden.json`, preview frames,
     README: unchanged. No other spec files touched.

## Correction (only proven causes)
1. **Test logic** (`certification_export_test.rs`): L2 clip-title
   assertions now read Producer-A `anim_opacity` + assert dynamic=None
   (TXT-024 gate); trace `titleContainerOpacity` sourced from
   `anim_opacity`; typewriter `dyn_at` retained (exception). Red-first:
   the :374 panic itself.
2. **Fixture set**: regenerated via `CERTIFICATION_WRITE=1` after full
   backup (`evidence/TXT-025-fixture-preregen-backup/` + hashes), accepted
   only after complete attribution above. New manifest = produced hashes.
   Golden spec untouched (SHA-256 `75EC58B5…CD7C2` verified before/after).

## Certification result
Verify mode: **PASS** — "certification verified: 9 artifacts
byte-for-byte (incl. final.mp4)", exit 0 (`TXT-025-certify.log`).
QC gate recorded in ledger. N9 closes at **contract** level only:
browser/native/visual/export-fidelity/performance retain prior states
(NOT TESTED / not_verified); the mp4-in-test proves pipeline production
in-process, not preview↔export fidelity.
