# 07 — Glossary and beginner's guide

This file assumes you know nothing about the internals. Every term is explained in the context of this project.

---

## 1. The 30-second picture

- **Parent repository** = the original app the feature came from. It is Python + a web server + its own frontend. It is kept on disk only as a reference; the editor does not run it.
- **Native port** = the same idea rewritten in Rust so it runs inside the editor without Python or a server.
- **Engine** = the Rust code that does the actual work (thinking).
- **Tauri command** = a function in Rust that the React UI can call across the boundary (the cable).
- **DTO** = "data transfer object" — the agreed shape of the data sent over that cable.
- **Event** = a message pushed from Rust to the UI (progress updates), instead of the UI repeatedly asking.
- **Timeline** = the editor's sequence of tracks and clips. It is the authoritative project state.
- **Candidate** = a proposed result that has not been accepted yet (a short video clip, or a group of caption words).

---

## 2. Caption concepts

| Term | Meaning here |
|---|---|
| **ASR / transcription** | Automatic Speech Recognition: turning audio into text. Done locally by whisper.cpp using a GGUF model file. |
| **GGUF** | The file format of the Whisper model weights. Two sizes are offered: Quality (~1.08 GB, needs ~4 GB RAM) and Lite (~190 MB, ~2 GB RAM). |
| **16 kHz mono PCM WAV** | The exact audio format the caption engine requires: 16,000 samples per second, one channel, uncompressed 16-bit samples. The shell converts any media to this with ffmpeg. |
| **Chunking** | Splitting long audio into overlapping pieces (30 s with 2 s overlap normally; 15 s/3 s when audio is noisy). Overlap avoids losing words at boundaries. |
| **Filler removal** | Deleting words like "um", "uh", "you know" before captioning. |
| **Hallucination guard** | A check that Whisper did not invent text that is not in the audio (here: comparing word counts). |
| **Dual scoring** | A quality score combining keyword retention and semantic similarity. In this port the semantic part is hard-coded to 1.0, so the score cannot reject anything. |
| **Power words** | Important words chosen by a deterministic heuristic; they are marked bold in the editor. The parent used an LLM for this; the port deliberately does not. |
| **Alignment** | Assigning start/end times to individual words. Here words are spread evenly across the sentence window; the parent used acoustic forced alignment (WhisperX). |
| **Drift clamp** | A small correction that keeps word/sentence times monotonic (no negative or overlapping time ranges). |
| **Caption layer** | The result structure: text + times + word-level bold flags, ready to become caption clips on the subtitle track. |
| **SRT / VTT** | Subtitle file formats. The native engine deliberately does **not** produce them; the editor's own renderer draws captions. |

---

## 3. Clipping concepts

| Term | Meaning here |
|---|---|
| **Short clip / crisp clip** | A 15–90 second vertical/horizontal excerpt built from three source pieces: hook, body, ending. |
| **Hook / body / ending** | The opening attention-grabber, the explanatory middle, and the concluding takeaway. Detected by simple text patterns ("what/how/why/imagine…", "therefore/so/in summary…"). |
| **Atomic segment** | A small timed piece of transcript (one sentence or merged short sentences) labelled hook, body, or ending. |
| **Interpolated timing** | When a sentence has a start and end but its words do not have precise times, words are placed at equal intervals. This is what the port does — deliberately, to preserve parent behaviour. |
| **Candidate triple** | One possible clip: one hook segment + one body segment + one ending segment, in chronological order with gaps ≤30 s. |
| **Score gate / hard constraints** | Rules that discard candidates: score ≥ 0.35, duration 15–90 s, gaps ≤30 s. This is why you may get fewer than 20 clips. |
| **Top-K / PREVIEW_TOP_K** | The maximum number of candidates kept and shown — **20**. There is no guaranteed minimum of 15. |
| **Ranking signals** | Six measurements used to order candidates: hook quality, narrative, context, density, retention, novelty. Each has a weight; a confidence-weighted blend produces the final score. |
| **MMR** | Maximal Marginal Relevance: a technique to avoid showing 20 nearly identical clips by rewarding diversity. It is implemented but never runs in normal use because candidates are already capped at 20. |
| **Span duration vs rendered duration** | `duration` is from hook start to ending end **including** dropped gaps; `rendered_duration_s()` is the real length of the MP4 after gaps are removed. Ranking uses the span, matching the parent. |
| **Artifact branch** | Extra metadata (story, blueprint, V10.1 evaluation) that the parent produced but did not feed into the final video. The port computes it and then discards it — same as the parent. |
| **V10.1** | A later generation of Trimora's optimisation layer (strategies, objectives, portfolio). Present structurally, simplified in logic, and inert. |

---

## 4. Bridge and architecture concepts

| Term | Meaning here |
|---|---|
| **Tauri** | The framework that lets the React frontend call Rust functions and receive Rust events inside a desktop app. |
| **`spawn_blocking`** | Running heavy Rust work on a background thread so the UI does not freeze. |
| **Publication gate / candidate-project rule** | Project rule: clone the project, mutate the clone, validate it, and only then publish. If validation fails, the original project is untouched. Clipping import does a lighter version (relationship validation only). |
| **Authoritative state** | The native project state is the source of truth. The UI must not keep its own competing copy or write project data directly. |
| **Revision / stale guard** | A counter that changes whenever the project changes. Import commands compare it; if it changed since the user clicked, the operation is rejected with `PROJECT_REVISION_STALE` instead of overwriting newer work. |
| **Historical preview** | A read-only view of an old project state. Imports are blocked while it is active, to avoid writing history into the live project. |
| **App-data** | A per-user folder for installed models and persisted clipping results. Caption models: `<app-data>/models`. Clipping results: `<app-data>/clipping/sets/`. (The clipping model path is currently wrong — see C-01.) |
| **Atomic write** | Writing to a temporary file, verifying, then renaming into place, so a crash never leaves half a file. |
| **Capability gating** | Checking whether a model/feature is available before offering an action (e.g. "Generate Captions" is disabled until a verified model exists). |

---

## 5. "What happens when I click…"

### …"Generate Captions"
1. The editor checks that a verified Whisper model is installed; if not, it opens the model setup dialog.
2. You choose language, words per sentence, and power-word level.
3. The shell converts the clip's audio to 16 kHz mono WAV with ffmpeg.
4. Rust measures quality, splits audio into chunks, and transcribes each chunk with local Whisper.
5. Text is cleaned, split into sentences, given even word timings, and marked with power words.
6. Results are converted to caption layers and **immediately written to the subtitle track**. (There is currently no review step — this is the main UX gap.)
7. Progress appears as a small overlay with a percent bar and Cancel.

### …"Clip this video"
1. Right-click a video clip on the timeline → the clipping panel opens.
2. It first checks for previously saved results for that clip and reopens them if present.
3. "Analyze clip" converts audio to WAV, transcribes it locally, then runs segmentation → features → candidate generation → ranking.
4. Every ranked candidate (up to 20) is rendered into a real MP4 and saved in app-data.
5. The panel shows video cards; you select the ones you want.
6. "Import N to timeline" asks Rust to insert them after the source clip in one undo batch, with a stale-revision guard.
7. "Delete results" removes the whole set — but is refused if any imported clip still references those MP4s.

---

## 6. How to read a finding in this report

Each finding has: **severity**, **evidence** (file:line), **impact** (what the user sees), and **fix** (what to change). Severity is about user-visible damage:

- **Critical** — the advertised feature cannot work at all.
- **High** — the feature works but behaves materially differently from what was promised, or can lose/alter user work without consent.
- **Medium** — correctness or maintainability risk with a narrower blast radius.
- **Low** — documentation drift, dead code, cosmetic issues.

The project's engineering standard adds a rule worth remembering: **"when in doubt between moving fast and losing user data, lose the speed, keep the data."** That is why result deletion refuses to touch MP4s referenced by the timeline, and why any new results panel must keep "close" distinct from "reject".
