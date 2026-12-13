# DEF-UAT-01 — Long-media drag-and-drop crash

Evidence basis: UAT-001 reports and preserved project under C:\Users\jishu\Documents\Octavius_Independent_UAT_001; read-only source inspection at c09a460 and pre-install candidate 010c450. The installed executable predates later source changes. No live interaction was performed because editing/export/baking would alter the preserved project or cache.

## 1. Original defect ID

DEF-UAT-01

## 2. Original observed behaviour

Two long videos with audio crashed the installed app roughly ten seconds after drop; WER APPCRASH 0xe0000008. One drop showed updated timeline length before termination; audio companion was absent.

## 3. Reproduction procedure

Use UAT media vd6s AV1/AAC (662.9 s) and ai.mp4 H.264/AAC (762 s); drag each from Project panel onto timeline, wait at least 15 s, compare WER and relaunch state.

## 4. Reproduction result

Historical 2/2; not rerun in this investigation. WER events reported at 01:08:42 and 02:08:43 IST; dump/stack not present in supplied Logs.

## 5. Relevant source files and exact function names

`timeline/timeline.tsx` `handleDrop`; `timeline/timeline-media-drop.ts` `prepareMediaDrop`; `src/store/upload-store.ts` `placeMediaDrop`, `addVideoWithAudioExtraction`, `addFileToTimeline`; `bridge/native-media-client.ts` `extractAudio`; `src-tauri/src/commands/media.rs` `octavius_extract_audio`; `utils/media-extraction.ts` `extractAudioOnly`.

## 6. Execution flow

Pointer/HTML drop → prepared upload → clip dispatched → background audio extraction through native IPC → FFmpeg decode/asset register, with web audio fallback → companion dispatch. Crash occurs after visible placement, before verified companion.

## 7. Authoritative state owner

Native project store owns committed clips; extraction task and native media asset store own audio operation; Windows process owns terminal crash.

## 8. Technical evidence

UAT `10_DEFECT_REGISTER.md`, B16/B22, B90/B91; `02_ENVIRONMENT_AND_BUILD_MANIFEST.md`; source has detached async extraction and native `spawn_blocking`. Error code alone does not identify the faulting instruction.

## 9. Exact root cause

INCONCLUSIVE. No crash dump, faulting module/stack, native extraction trace, or IPC timeline ties the exception to a particular operation.

## 10. Why the root cause produces the observed symptom

The asynchronous post-placement work matches the delay and absent audio, but decoder, fallback, memory, and native process failure remain competing explanations.

## 11. Proposed minimal correction

After fault isolation, contain the exact failing operation at its owner and preserve transaction/error semantics; do not choose a decoder-specific fix yet.

## 12. Potential side effects and dependent modules

Media import, audio extraction, native worker lifecycle, WebView memory, asset persistence, cancellation.

## 13. Required regression tests

Original two files plus short control, video-only and audio-present controls, repeated placement/cancel, no crash, bounded resources, correct companion/rollback.

## 14. Remaining uncertainties

Faulting stack/module; whether native FFmpeg or browser fallback ran; exact exception origin; whether installed binary matches candidate source.
