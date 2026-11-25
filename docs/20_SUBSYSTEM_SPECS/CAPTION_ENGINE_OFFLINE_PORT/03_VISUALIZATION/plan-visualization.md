# Pre-visualization of the Plan

Machine-readable twin: `plan-graph.json` (same ids: `WP-…`, `G-…`). Diagrams use Mermaid.

---

## 1. Source system (what exists today)

```mermaid
flowchart TD
    A[Uploaded video] --> B[FastAPI POST /api/jobs]
    B --> C[SQLite jobs row + daemon thread]
    C --> D[ffmpeg: video to temp WAV]
    D --> E[librosa: SNR + speech rate]
    E --> F[pydub: overlapping MP3 chunks]
    F --> G[Groq Whisper large-v3]
    G --> H[lang detect + filler removal]
    H --> I[Groq Llama 3.3 70B refine]
    I --> J[Hallucination guard + dual score + confidence]
    J --> K[Order-safe merge + sentence split]
    K --> L[WhisperX wav2vec2 alignment]
    L --> M[Drift clamp + validation]
    M --> N[Groq Llama per segment: power words]
    N --> O[SRT + VTT renderer]
    O --> P[DB + WebSocket progress]
    P --> Q[Browser preview / export]
```

---

## 2. Target system (offline, embedded)

```mermaid
flowchart TD
    T[Editor timeline audio 16 kHz mono WAV] --> U[octavius-captions run_pipeline]
    MM[Model Manager: local GGUF] --> U
    U --> V[Decode + in-memory chunks + fade]
    V --> W[Quality metrics: rustfft]
    W --> X[whisper.cpp: transcription + word timestamps]
    X --> Y[Text logic + scoring gates]
    Y --> Z[Deterministic power-word detection]
    Z --> R[Vec Segment with Word.start/end/score/is_power]
    R --> S[Editor adapter: caption layers on timeline]
    S --> EX[Existing editor export system - out of scope]
    U -. progress callback .-> PI[Editor progress UI]
```

**Key deletions vs. source:** no video input, no ffmpeg, no temp files, no cloud calls, no SRT/VTT, no HTTP/WS/DB, no per-segment LLM.

---

## 3. Target crate module map

```mermaid
flowchart LR
    LIB[lib.rs M-25] --> PIPE[pipeline.rs M-03]
    LIB --> MM[models/manager.rs M-21]
    PIPE --> AUD[audio.rs M-04]
    PIPE --> QUAL[quality.rs M-05]
    PIPE --> TR[transcription.rs M-06]
    PIPE --> ALN[alignment/engine.rs M-07]
    PIPE --> TXT[text/* M-10..M-15]
    PIPE --> SC[scoring/* M-16..M-18]
    PIPE --> PW[power/detect.rs M-19]
    PIPE --> LLM[llm/refine.rs M-20]
    PIPE --> OBS[observability.rs M-23]
    TR --> MM
    ALN --> MM
    LLM --> MM
    TXT --> TYPES[types.rs M-01]
    SC --> CFG[config.rs M-02]
    PW --> CFG
    AUD --> TYPES
```

---

## 4. Model Manager state machine

```mermaid
stateDiagram-v2
    [*] --> NotInstalled
    NotInstalled --> Downloading: user clicks Download
    NotInstalled --> ImportingLocal: user supplies GGUF path
    Downloading --> Verifying: bytes complete
    Verifying --> Installed: SHA-256 OK
    Verifying --> Failed: hash mismatch
    ImportingLocal --> Verifying
    Installed --> Loaded: engine loads model
    Loaded --> Installed: unload
    Failed --> NotInstalled: discard partial file
    Failed --> Downloading: retry
```

**Rule:** no transition from `NotInstalled`/`Failed` into inference. Missing model => `MODEL_NOT_INSTALLED` error, never a silent smaller-model substitute (D-07).

---

## 5. Work-package dependency graph

```mermaid
flowchart TD
    WP01[WP-01 Foundation P0] --> WP02[WP-02 Pure ports P1]
    WP01 --> WP03[WP-03 Engines P2]
    WP02 --> WP03
    WP03 --> WP04[WP-04 Model Manager P3]
    WP02 --> WP05[WP-05 Pipeline + API P3]
    WP03 --> WP05
    WP04 --> WP05
    WP05 --> WP07[WP-07 Golden parity P3]
    WP03 --> WP07
    WP05 --> WP08[WP-08 Caption-layer adapter P4]
    WP07 --> WP09[WP-09 Cross-platform P4]
    WP08 --> WP10[WP-10 Acceptance P4]
    WP09 --> WP10
```

---

## 6. Data ownership (one owner per property — repo rule §4)

```mermaid
flowchart LR
    A[audio.rs owns samples + chunk times] --> B[transcription.rs owns raw text]
    B --> C[language/text modules own cleaned text]
    C --> D[alignment/engine.rs owns Word start/end/score]
    D --> E[drift.rs adjusts timestamps]
    E --> F[power/detect.rs owns is_power exclusively]
    F --> G[types.rs holds immutable PipelineResult]
    G --> H[editor adapter serializes to caption layers]
```

---

## 7. Scope fence (what is deliberately outside)

```mermaid
flowchart LR
    subgraph IN[octavius-captions core]
        A1[Audio decode/chunk/fade]
        A2[Quality + text logic]
        A3[whisper.cpp + llama.cpp]
        A4[Power words deterministic]
        A5[Segments out]
    end
    subgraph OUT[Not in this conversion]
        B1[Video upload / job queue]
        B2[REST / WebSocket / SQLite]
        B3[SRT / VTT / burn-in / export]
        B4[Frontend / caption template UI]
        B5[Timeline placement logic]
    end
    A5 --> B5
```

`B3` is explicitly owned by the editor's existing export system; `B5` by the editor adapter.
