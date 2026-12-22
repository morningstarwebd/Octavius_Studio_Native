# 07 · GAP-05 NODE COMPOSITING IMPLEMENTATION BLUEPRINT

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell)
- **Role:** repo-inspection subagent producing an implementation blueprint
- **Date:** 2026-12-22
- **Method:** source-only inspection. No build, no test run, no runtime capture. Every claim is anchored to `path:line` or explicitly classified.
- **Write scope:** this document only. No application source, test, configuration or manifest was modified.
- **Classification vocabulary:** **VERIFIED** (read in source), **PARTIALLY VERIFIED** (some anchors read, others inferred from a verified structure), **INFERRED** (reasoned from source but not directly proven), **NOT FOUND** (searched and absent, with the search boundary stated), **NOT TESTED** (exists but no execution evidence), **BLOCKED** (cannot be decided or done with the current evidence/tooling).

---

## 0. Executive summary

Octavius already owns a real GPU render DAG. It is **not** a compositing environment:

| Fact | Evidence | Class |
|---|---|---|
| `RenderGraph` represents exactly one evaluated output frame | `rust/export/crates/render-graph/src/types.rs:6-8` | VERIFIED |
| The node set is a closed enum of 14 variants | `types.rs:139-312` | VERIFIED |
| The graph is built from the timeline every frame, never stored | `rust/export/crates/renderer/src/pipeline.rs:1263-1269` | VERIFIED |
| Node identity is a per-build counter (`__node_1`, `__node_2`, …) | `rust/export/crates/render-graph/src/builder.rs:63-69` | VERIFIED |
| The graph is `Serialize` only — no `Deserialize`, so it cannot round-trip as a document | `types.rs:75-88`, `types.rs:139` | VERIFIED |
| Ports carry only a node id, no socket index or value type | `types.rs:104-115` | VERIFIED |
| Cycle detection exists in validation (Kahn) | `rust/export/crates/render-graph/src/validate.rs:416-473` | VERIFIED |
| The GPU executor walks nodes in topological order per frame | `rust/export/crates/gpu/src/executor/core.rs:265-309` | VERIFIED |
| The CPU renderer never consumes `RenderGraph`; it renders `EvaluatedFrame` directly | `pipeline.rs:1283-1292`; `rust/export/crates/renderer/src/timeline/core.rs:297` | VERIFIED |
| No user graph model, graph command or graph UI exists | §E1.9 | NOT FOUND |

The blueprint's core principle: **the user graph is a persisted plan; the internal DAG stays an ephemeral compiled artifact.** The user graph compiles into the existing `RenderNode` vocabulary so the executor, shaders, pooling and validation are reused rather than reimplemented.

### First scope (deliberately small)

A **clip-local composite graph** with seven node kinds, each mapping 1:1 to an existing `RenderNode` variant:

`Source` → (`EffectStack` | `MaskNode` | `Transform` | `Crop` | `Merge`) → `Output`

- One graph per clip, optional; when absent the existing builder path is byte-identical.
- Exactly one `Source` node (the clip's decoded media at the current frame).
- Branching and merging are allowed; that is the only capability a linear effect stack does not already have.
- No new pixel algorithm, no new shader, no new effect.
- No Fusion-style 3D, tracking, particles, expressions, or sub-graphs in v1.

---

## E1 · Existing implementation map

### E1.1 The graph contract (`render-graph/src/types.rs`)

The header states the ephemeral, per-frame nature:

```rust
// types.rs:6-9
// A RenderGraph represents exactly one evaluated output frame.
// It is a DAG of RenderNodes connected via Port references.
// All values are already-evaluated concrete floats — no timeline logic.
// Renderer-agnostic: no GPU handles, no CPU buffer references.
```

The document shape:

```rust
// types.rs:75-88
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderGraph {
    pub nodes: Vec<RenderNode>,
    pub output_node: String,
    pub frame_width: u32,
    pub frame_height: u32,
    pub background_color: [f32; 4],
    pub working_format: WorkingFormat,
    pub alpha_mode: AlphaMode,
    pub color_space: ColorSpace,
}
```

`Serialize` only: the graph is a forensic/logging artifact, not a loadable document (`types.rs:75`, `139`). The forensic dump that consumes it is at `pipeline.rs:1337-1349`.

The 14 node variants (`types.rs:139-312`), in declared order:

| # | Variant | Lines | Inputs | Output kind |
|---|---|---|---|---|
| 1 | `Media` | 142-166 | none (provider lookup) | image |
| 2 | `Copy` | 169 | image | image |
| 3 | `SolidColor` | 172-177 | none | image |
| 4 | `Shape` | 181-189 | none | image |
| 5 | `Transform` | 200-217 | image | image |
| 6 | `Crop` | 220-227 | image | image |
| 7 | `EffectStack` | 230-234 | image | image |
| 8 | `Transition` | 237-255 | image A, image B | image |
| 9 | `Composite` | 258-261 | N layers | image |
| 10 | `Adjustment` | 264-269 | image (accumulator) | image |
| 11 | `Text` | 276-292 | none | image |
| 12 | `MaskNode` | 295-299 | image | image |
| 13 | `GlobalGrading` | 304-308 | image | image |
| 14 | `Output` | 311 | image | terminal |

Ports are untyped node references:

```rust
// types.rs:104-115
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Port {
    pub node_id: String,
}
```

`EffectOp` carries an effect id, kind, flat parameter struct, pipeline stage and canonical masks (`types.rs:337-347`). `CompositeLayer` carries the input port, blend mode, opacity, z-index, source/dest rects, optional affine transform, `source_has_alpha`, a blend-mode parameter and a non-serialized `order_rank` tiebreaker (`types.rs:427-464`).

### E1.2 Builder (`render-graph/src/builder.rs`, 61,550 bytes)

- `build_with_format` is the production entry; it delegates to `build` and then stamps the working format/alpha/colour contract (`builder.rs:32-45`).
- `build` creates a fresh `Vec<RenderNode>` and a per-call counter:

```rust
// builder.rs:63-69
let mut nodes: Vec<RenderNode> = Vec::new();
let mut node_counter: u64 = 0;

let mut next_id = || -> String {
    node_counter += 1;
    format!("__node_{}", node_counter)
};
```

- Per visible clip it emits a chain (comment `builder.rs:75`), with effects before crop/transform for media (comment `builder.rs:511-517`; code `529-549`), mask attachment after the source chain (`builder.rs:328-330`), and composite layers sorted by `(z_index, order_rank)` (`builder.rs:359-363`).
- Transitions: one `Transition` node per pair; BETWEEN requires two real clip chains and returns a typed error when the partner is missing (`builder.rs:119-315`; error type `types.rs:367-400`).
- Merged clips recurse through `build_clip_source` per entry with a synthetic `EvaluatedClip` (`builder.rs:1135-1243`).
- Adjustment nodes reference the pseudo-port `"__composite_accumulator"` (`builder.rs:1039-1059`), materialized by the executor (`gpu/src/executor/core.rs:284-302`).
- Output is a single `Output { input }` node (`builder.rs:410-415`).

### E1.3 Validation (`render-graph/src/validate.rs`)

`validate()` checks, in order: working-format/alpha/colour contract (`validate.rs:106-114`), duplicate node ids (`117-123`), output existence (`125-130`), dangling port targets (`132-164`), NaN (`166-169`), negative dimensions (`171-174`), empty composites (`176-185`), then topological sort for cycles and output reachability (`187-198`).

```rust
// validate.rs:469-471
if sorted.len() != n {
    return Err(RenderGraphValidationError::CycleDetected);
}
```

The topological sort is Kahn's algorithm over port references (`validate.rs:416-473`), skipping the `__composite_accumulator` placeholder (`444-446`).

### E1.4 Execution (`gpu/src/executor/core.rs`)

`execute_to_textures(graph, providers, frame_idx, exec_idx)` validates first, dispatches FP16 graphs to the FP16 executor, then walks the graph:

```rust
// core.rs:265-271
let node_map: HashMap<&str, &RenderNode> =
    graph.nodes.iter().map(|n| (n.node_id(), n)).collect();
let sorted = topological_order(graph)?;

let mut outputs: HashMap<String, Arc<wgpu::Texture>> = HashMap::new();

for (exec_idx, &node_id) in sorted.iter().enumerate() {
```

`topological_order` is defined at `gpu/src/executor/types.rs:674`. Intermediate textures are returned to a pressure-aware pool after execution (`core.rs:346-417`): 64 MB normal / 32 MB elevated / 0 critical, max 4 per size and 16 total.

### E1.5 Pipeline integration and CPU/GPU routing

The graph is rebuilt every frame from the evaluated frame:

```rust
// renderer/src/pipeline.rs:1263-1269
let mut graph = match RenderGraphBuilder::build_with_format(
    evaluated,
    self.width,
    self.height,
    graph_background,
    WorkingFormat::from_profile(self.profile),
) {
```

The GPU executes when the frame is not cancelled and carries no CPU-only feature (`pipeline.rs:1240-1246`). The routing predicates are `pipeline.rs:301-411`: CPU-only transitions, CPU-only effects, time interpolation, frame blend, Input LUT; the FP16 profile rejects a subset up front (`pipeline.rs:401-411`) and never falls back. On a GPU failure the RGBA8 path falls through to the CPU renderer (`pipeline.rs:1544-1561`); the quality profile errors.

Critically, the CPU fallback does **not** execute the graph: it calls `self.cpu.render_frame_timed(evaluated, providers)` (`pipeline.rs:1283-1292`), i.e. the CPU renderer is an independent renderer of `EvaluatedFrame` (`renderer/src/timeline/core.rs:297`).

### E1.6 Caches and resource budgets

| Cache | Key / bound | Evidence |
|---|---|---|
| GPU texture pool | size-keyed; 64 MB normal, 4/size, 16 total | `gpu/src/executor/core.rs:346-417` |
| Last-good media textures | LRU, 256 MB, 8 entries | `gpu/src/executor/types.rs:348-356`; `gpu/src/resource_budget.rs:19-32` |
| Matte textures | cleared every execution | `gpu/src/executor/core.rs:220-222` |
| Readback ring | bounded ring of 4 | draft 05 §2.4 (`gpu/src/readback_ring.rs:30-59`) |
| Preview segment cache | content-addressed chunk key: schema + renderer build + profile + canonical dependency projection | `rust/engine/crates/octavius-preview-cache/src/key.rs:38-54`, `81-111` |

The preview cache key is the only persistent pixel cache. Its dependency hash covers the canonical chunk projection (`deps.rs:565+`), including each clip's canonical `details` JSON (`deps.rs:657-660`) and effects (`deps.rs:661-664`).

### E1.7 Upstream evaluation and keyframes

`EvaluationEngine::evaluate(&ProjectState, &FrameContext) -> EvaluatedFrame` (`evaluation/src/lib.rs:75-78`) is stateless apart from cancellation (`46-73`). Keyframe sampling happens here, not in the graph: the production sampler is `sample_track` / `sample_track_checked` (`evaluation/src/keyframe_eval.rs:50-80`). The graph builder receives already-concrete values (`types.rs:7-9`).

`ProjectState` is the evaluated input document: tracks, clips, transitions, keyframe tracks, fonts, global grading (`rust/export/crates/snapshot/src/project_state.rs:14-28`).

### E1.8 Persistence

Project persistence is the `octavius-format` envelope with `CURRENT_SCHEMA_VERSION = 1` and an empty migration registry (`rust/engine/crates/octavius-format/src/lib.rs:31-38`). The project model is a flat id-keyed document; `Clip.details` is untyped JSON for TS parity (`octavius-core/src/model.rs:113-176`, `141`).

### E1.9 What is absent, and how that was established

| Claim | Method | Result | Class |
|---|---|---|---|
| No user node-graph model or editor in the UI | `grep -i 'node graph\|nodeGraph\|NodeGraph\|node-editor\|nodeEditor'` over `apps/editor-ui/src/**/*.{ts,tsx}` | 0 matches | NOT FOUND |
| No node-graph command family | `grep 'GRAPH\|NODE_'` in `octavius-core/src/commands.rs` | only `SET_AUDIO_GRAPH_PANEL_OPEN/POSITION` (`commands.rs:376-378`), an audio panel UI state, not compositing | NOT FOUND |
| No `RenderGraph` persistence | read `types.rs` derives | `Serialize` only, no `Deserialize` | VERIFIED absent |

Search boundary: first-party `.rs` under `rust/` and `.ts/.tsx` under `apps/editor-ui/src`, excluding `vendor`, `target`, `node_modules`.

---

## E2 · Change inventory

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `rust/export/crates/render-graph/src/user_graph.rs` | User graph document types, validation, migration, topological compile | CREATE | The persisted model must live beside the compiler it feeds, but separate from `RenderNode` | `types.rs` |
| `rust/export/crates/render-graph/src/types.rs` | Add stable-id-aware node emission support; optionally `Deserialize` for graph diagnostics | EXTEND | Compiled ids must embed user ids; today ids are positional (`builder.rs:63-69`) | `user_graph.rs` |
| `rust/export/crates/render-graph/src/builder.rs` | New `build_clip_graph_chain` entry called from `build_clip_source` | EXTEND | Compile user graph into the existing node vocabulary; no second compositor | `user_graph.rs`, `types.rs` |
| `rust/export/crates/evaluation/src/types/mod.rs` (or `compositing.rs`) | `EvaluatedClip.composite_graph: Option<EvaluatedCompositeGraph>` | EXTEND | The builder cannot see `ProjectState`; graph params must be evaluated upstream like effects/masks | `evaluation/src/clip_eval.rs` |
| `rust/export/crates/evaluation/src/clip_eval.rs` | Evaluate the graph attached to a clip (static params in v1) | MODIFY | One evaluation authority | `keyframe_eval.rs` |
| `rust/engine/crates/octavius-core/src/model.rs` | Persist graph documents (`Project.graphs` + `Clip.details.graphId`, PROPOSED) | EXTEND | Project document is the only durable authority | TS mirror |
| `rust/engine/crates/octavius-core/src/commands.rs` | `GRAPH_ADD_NODE`, `GRAPH_REMOVE_NODE`, `GRAPH_CONNECT`, `GRAPH_DISCONNECT`, `GRAPH_SET_NODE_PARAMS`, `GRAPH_SET_OUTPUT`, `GRAPH_MOVE_NODE` | EXTEND | All edits must flow through the 118-command reducer boundary | `command_registry.rs` |
| `rust/engine/crates/octavius-core/src/reducer/graph.rs` | Reducer arms with validation and cycle refusal | CREATE | Reducer is the mutation boundary (`reduce.rs:25-31`) | `commands.rs`, `user_graph.rs` |
| `rust/engine/crates/octavius-core/src/command_registry.rs` | Register the new variants and capability classes | MODIFY | Registry is the declared capability manifest | `commands.rs` |
| `rust/engine/crates/octavius-format/src/lib.rs` | Optional-field load (no schema bump) plus graph-schema migration hook | EXTEND | Old projects must load; graph `version` migrates independently | `model.rs` |
| `rust/engine/crates/octavius-preview-cache/src/deps.rs` | Hash graph content if stored outside `details` | MODIFY | Stale preview pixels otherwise (`deps.rs:657-660` covers details only) | `model.rs` |
| `rust/engine/crates/octavius-vcs/src/adapter/graph.rs` | Graph merge adapter or explicit unsupported declaration | CREATE | VCS adapters declare owned properties per subsystem | `octavius-vcs/src/adapter/mod.rs` |
| `rust/export/crates/renderer/src/pipeline.rs` | CPU policy for graph frames (refuse or interpret) | MODIFY | CPU must never silently ignore a graph (`pipeline.rs:1283-1292`) | `render-graph` |
| `apps/editor-ui/src/features/editor/panels/composite-graph/*` | Graph editor panel | CREATE | No graph UI exists | Tauri command surface |
| `apps/desktop/src-tauri/src/commands/graph.rs` | Read/write graph through the Store | CREATE | Shell owns IPC | `octavius-app` |
| `rust/export/crates/render-graph/tests/user_graph_compile.rs` | Compile/round-trip/cycle/limit tests | TEST ONLY | Acceptance in E8 | — |

No row is REMOVE or DEPRECATE: nothing existing is deleted. `RenderGraph` remains the executor contract.

---

## E3 · Proposed contracts

All items in this section are **PROPOSED**. None exists in the repository today.

### E3.1 Document model (PROPOSED)

```rust
// PROPOSED — does not exist
#[derive(Serialize, Deserialize)]
pub struct CompositeGraph {
    pub id: String,              // UUID, minted once, never reused
    pub version: u32,            // graph schema version, begins at 1
    pub nodes: Vec<GraphNode>,
    pub connections: Vec<GraphConnection>,
    pub output: Option<GraphNodeId>,
}

pub struct GraphNode {
    pub id: GraphNodeId,         // stable UUID
    pub kind: GraphNodeKind,
    pub position: [f32; 2],       // editor canvas position
    pub enabled: bool,
    pub label: Option<String>,
}

pub enum GraphNodeKind {
    Source,                      // the clip's media at the current frame
    Effect { effects: Vec<Effect> },   // existing octavius-core Effect
    Mask { masks: Vec<Mask> },         // existing mask model
    Transform { transform: Transform },// existing transform model
    Crop { crop: Crop },
    Merge { a: BlendMode, b: BlendMode, opacity_a: f64, opacity_b: f64 },
    Output,
}

pub struct GraphConnection {
    pub from: GraphNodeId,
    pub from_port: PortId,        // "image"
    pub to: GraphNodeId,
    pub to_port: PortId,          // "image" | "a" | "b"
}
```

`GraphNodeId` is a newtype over `String` (UUID). The graph uses existing `Effect`, `Mask`, `Transform` and `BlendMode` types so parameter semantics cannot drift from the timeline.

### E3.2 Typed sockets (PROPOSED)

```rust
// PROPOSED
#[non_exhaustive]
pub enum PortValueType { Image }   // Mask / Matte reserved, not produced in v1
```

v1 defines every port as `Image`. The enum is `#[non_exhaustive]` so adding `Mask` later is not a breaking change. Connection validation requires equal types; the type of each declared port is part of the node kind's schema, not stored in the document.

### E3.3 Stable compiled identity (PROPOSED)

Compiled `RenderNode.node_id` = `ug:{graph_id}:{node_id}` for one-node emissions and `ug:{graph_id}:{node_id}#{sub}` when a graph node expands to several render nodes (Merge → Composite + layers).

Rationale: `__node_N` changes whenever any upstream node is inserted (`builder.rs:63-69`), so it cannot key diagnostics, caches or user-visible node selection. The proposed ids are deterministic for a given graph and frame-independent.

### E3.4 Evaluation contract (PROPOSED)

```rust
// PROPOSED
pub struct EvaluatedCompositeGraph {
    pub graph_id: String,
    pub nodes: Vec<EvaluatedGraphNode>, // params resolved, keyframes sampled
    pub connections: Vec<GraphConnection>,
    pub output: GraphNodeId,
}
```

Attached as `EvaluatedClip.composite_graph: Option<EvaluatedCompositeGraph>`. The builder consumes it; the executor is unchanged.

### E3.5 Compile contract (PROPOSED)

- `compile_graph(graph, clip_ctx) -> Result<Vec<RenderNode>, GraphCompileError>`
- Preconditions: exactly one enabled `Source`; exactly one `Output`; `output` points at it; all ports type-check; graph is acyclic; every node reachable from `Output` or explicitly retained; node count ≤ 32; longest path ≤ 16.
- Postconditions: the returned tail is a single image node id; all emitted `RenderNode` ids are unique and match the E3.3 scheme; no `Output` node is emitted by the compiler (the builder owns the final Output).
- Errors are typed and carry graph id, node id and port: `DuplicateNodeId`, `UnknownNode`, `TypeMismatch`, `Cycle`, `MissingOutput`, `MultipleSources`, `NodeBudgetExceeded`, `UnsupportedNodeOnBackend`, `GraphVersionUnsupported`.

### E3.6 Graph schema migration (PROPOSED)

```rust
// PROPOSED
pub const GRAPH_SCHEMA_VERSION: u32 = 1;
pub type GraphMigration = fn(serde_json::Value) -> Result<serde_json::Value, GraphMigrationError>;
pub const GRAPH_MIGRATIONS: &[GraphMigration] = &[];
```

Mirrors the project migration registry (`octavius-format/lib.rs:34-38`), scoped to the graph envelope so graph versions evolve independently of project schema version 1.

---

## E4 · Integration path

### E4.1 Pipeline position

```mermaid
flowchart TD
    A[Project document<br/>Project.graphs + Clip.details.graphId] --> B[ProjectState<br/>snapshot/project_state.rs:14-28]
    B --> C[EvaluationEngine::evaluate<br/>evaluation/src/lib.rs:75-78]
    C --> D[EvaluatedFrame<br/>clip.composite_graph evaluated]
    D --> E[RenderGraphBuilder::build_with_format<br/>render-graph/builder.rs:32-45]
    E --> F{Working format / backend}
    F -->|GPU RGBA8 or FP16| G[RenderGraphExecutor<br/>gpu/executor/core.rs:203-309]
    F -->|CPU fallback| H[TimelineRenderer<br/>renderer/timeline/core.rs:297]
    G --> I[RenderedFrame]
    H --> I
    I --> J[Preview cache key<br/>octavius-preview-cache/key.rs:38-54]
```

### E4.2 Step-by-step

1. **Author:** the UI (or an agent) sends `GRAPH_*` commands; the reducer validates and stores the graph in the project document.
2. **Snapshot:** the graph travels to `ProjectState` with the clip (the snapshot already carries `details` as a JSON map, `snapshot/project_state.rs:45-62`; if a typed field is chosen it must be added there).
3. **Evaluate:** `clip_eval` resolves the graph for the clip, samples keyframes (none in v1), and stamps `EvaluatedClip.composite_graph`. Disabled nodes are dropped; unsupported clip types produce a typed evaluation result.
4. **Build:** `build_clip_source` sees `composite_graph` and calls `build_clip_graph_chain` instead of the default media chain. The returned tail flows into the existing mask chain and composite layer (`builder.rs:328-356`), so placement, opacity and z-order semantics are untouched.
5. **Execute:** unchanged GPU executor.
6. **Cache:** if the graph is stored in `Clip.details`, the preview dependency hash already covers it (`deps.rs:657-660`). If a typed field is added, `deps.rs` must hash it.
7. **Undo/redo:** each `GRAPH_*` command is one history entry through the existing dispatch (`octavius-app/src/dispatch.rs`), snapshot fallback initially (`history.rs` entry kinds, draft 02 §5).
8. **Agent editing:** Agent X already dispatches the same `EditorCommand` envelope (01 §4.10); graph commands are therefore available to the agent with no second API. A read-only `graph_describe` query should return the canonical graph JSON.

### E4.3 Timeline integration rules (v1)

| Rule | Reason |
|---|---|
| Graph attaches to one clip; the clip keeps its timeline placement | Builder returns the source tail; `dest_rect` still rides on the composite layer (`types.rs:191-217`) |
| Clips with transitions, merged clips, text/caption, adjustment and shapes are rejected with a typed reason | Their builder paths are structurally different (`builder.rs:119-315`, `695-934`, `1039-1059`, `1135-1243`) |
| Audio clips never carry a graph | No image output (`builder.rs:83-89`) |
| Exactly one media `Source` node | Avoids inventing multi-source decoding and provider-key ownership in v1 |
| Effect nodes restricted to GPU-supported kinds | 22 kinds are pinned CPU-only (`rust/export/crates/protocol/src/effect_backends.rs:9-105`); the graph runs on GPU in v1 |

---

## E5 · Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Absent
    Absent --> Draft: GRAPH_ADD_NODE (creates graph id)
    Draft --> Valid: output set + validation passes
    Valid --> Draft: node/connection/param edit
    Valid --> Compiled: per-frame compile
    Compiled --> Executed: GPU executor
    Compiled --> Rejected: compile error
    Rejected --> Draft: user fixes
    Executed --> [*]: frame delivered
    Draft --> Deleted: GRAPH_DELETE (removes graph)
    Deleted --> [*]
```

| Stage | Owner | Contract |
|---|---|---|
| Authoring | `octavius-core` reducer | Every mutation validated; invalid connection rejected without mutation (fail-closed, like `timeline_ops.rs:153-173`) |
| Persistence | `octavius-format` | Optional field; old projects load unchanged; graph `version` migrated on load |
| Evaluation | `ner-evaluation` | Per frame; graph is pure input; no state carried between frames |
| Compilation | `render-graph` | Pure function of evaluated graph + canvas; deterministic ids |
| Execution | `ner-gpu` | Unchanged; texture pool bounds memory |
| Invalidation | preview cache | Content hash changes on any graph edit |
| Undo | `octavius-app` history | One entry per command; batchable per gesture |
| Deletion | reducer | Removing a graph also clears the clip reference; no dangling ids |

Lifetime rules: a graph document lives as long as the project (or until deleted); compiled nodes live for one frame; GPU textures live within the executor's pool and are reclaimed after each frame (`core.rs:346-417`).

---

## E6 · Concurrency and performance (8 GB RAM baseline)

### E6.1 Memory model

| Item | Size | Source |
|---|---|---|
| 1080p RGBA8 texture | 1920×1080×4 ≈ 8.29 MB | `resource_budget.rs:23-25` states ≈8.3 MB |
| 1080p FP16 texture | ≈16.6 MB | `WorkingFormat::bytes_per_pixel` 8 (`types.rs:31-33`) |
| GPU texture pool ceiling | 64 MB normal | `core.rs:349-352` |
| Last-good media ceiling | 256 MB / 8 entries | `resource_budget.rs:26-32` |

A graph with 10 live 1080p RGBA8 intermediates is ~83 MB, already above the pool ceiling, so the pool will evict rather than grow; peak VRAM is dominated by live `outputs` in the executor map, which holds every node texture until the frame ends (`core.rs:269-305`). The node budget (32) is therefore a hard memory control, not a UX nicety. At the 8 GB RAM baseline, host memory is not the constraint for the graph itself; GPU/VRAM is.

### E6.2 CPU cost

- Graph validation per frame is O(V+E) (Kahn, `validate.rs:416-473`) plus the user-graph validation in the reducer (edit-time only).
- Compilation is O(V+E) and allocation-light: one `Vec<RenderNode>`.
- Recommended: compile once per evaluated frame, never per node.

### E6.3 Concurrency

- The render worker is the only consumer of one `RenderPipeline`; the executor is `&mut self` (`core.rs:203-209`), so graph execution is single-threaded per frame. No shared graph state is introduced.
- GPU executor already shares the device via an `Arc` handle block with a process-unique `device_generation` (draft 05 §2.4). No new locking is required.
- Document edits are serialized through the Store (`parking_lot::Mutex`), and lock order is documented in `state/core.rs:54-60`. Graph commands add no new lock.
- Matte textures are cleared per execution (`core.rs:220-222`); a graph that adds more mask nodes must not assume cross-frame matte caching.

### E6.4 Backpressure

- Preview requests are cancellable (`evaluation/src/lib.rs:83-89`; `pipeline.rs:1118-1133`). Graph compile should check the same cancel flag between nodes.
- Export uses the streaming audio path but video frames are still per-frame; the graph adds node count, not frame buffering. No new queue is introduced.

---

## E7 · Failure handling

| Failure | Detection | Behaviour | Precedent |
|---|---|---|---|
| Graph JSON malformed / unknown version | Load-time deserialize + version check | Refuse the graph, keep the project loadable, report by graph id; clip renders the default chain and is flagged | `octavius-format` load repair refuses contradictory pairs by name (`load_repair.rs:11-28`) |
| Duplicate node id | Reducer validation on add | Reject command, no mutation | `RenderGraphValidationError::DuplicateNodeId` (`validate.rs:75-77`) |
| Connection type mismatch | Reducer connect | Reject, typed error with ports | New |
| Cycle attempt | DFS on connect + Kahn at compile | Reject the connecting command | `validate.rs:469-471` |
| Multiple sources / missing output | Reducer + compile | Graph invalid; UI shows error; compile refuses | `validate.rs:125-130` |
| Node budget exceeded | Compile | Typed refusal; default chain renders; error surfaces in UI | New |
| Effect kind CPU-only | Compile | Reject node at edit time with the pinned-backend reason | `protocol/src/effect_backends.rs:9-105` |
| GPU unavailable | Pipeline preflight | **Never silently render the ungraphed chain.** RGBA8 preview: refuse the graph frame with a visible error state; export: preflight error | FP16 never falls back (`pipeline.rs:1615-1624`); GPU failure falls back today (`1544-1561`) |
| GPU device lost mid-frame | Executor | Existing device-lost handling; graph is rebuilt next frame | `core.rs:251-256` |
| Transition/merged/text clip carries a graph | Evaluation | Typed rejection; default chain; diagnostic | New |
| Cache poisoning | Preview key | Graph content is in the dependency hash; a mismatch is a safe miss, never a wrong hit | `key.rs:1-11` |

The critical rule: **a graph must never be silently ignored**. Today the CPU path would ignore it (`pipeline.rs:1283-1292`), so the pipeline must explicitly check `evaluated.clips.iter().any(|c| c.composite_graph.is_some())` before choosing the CPU path, and either refuse or run a CPU interpreter (unresolved decision U-3).

---

## E8 · Measurable tests and acceptance

### E8.1 Unit (compile + validation)

1. A graph with `Source → Effect → Output` compiles to exactly `Media`, `EffectStack` and no `Output`; the tail equals the `EffectStack` id.
2. A diamond `Source → {Effect A, Effect B} → Merge → Output` compiles to two independent branches and one `Composite` with two layers.
3. Connecting `Output` back to `Source` is rejected with `Cycle` and the document is unchanged.
4. Connecting an `Image` port to a nonexistent node is rejected with `UnknownNode`.
5. Two `Source` nodes are rejected with `MultipleSources`.
6. No `Output` is rejected with `MissingOutput`.
7. Node 33 is rejected with `NodeBudgetExceeded`.
8. Compiled ids match `ug:{graph}:{node}` exactly and are unique across a 100-frame sweep.
9. Graph version 2 with `GRAPH_MIGRATIONS` empty fails with `GraphVersionUnsupported`; with a registered migration it loads migrated.
10. Determinism: compiling the same graph twice yields byte-identical serialized JSON.

### E8.2 Reducer (document)

11. Each `GRAPH_*` command round-trips through the project JSON and re-reduces to the same graph.
12. A rejected connection leaves the project byte-identical.
13. Undo after each command restores the previous graph exactly.
14. A graph edit marks the preview dependency hash dirty (if a typed field is used, the `deps.rs` test must fail before the change and pass after).

### E8.3 Integration (render)

15. **Timeline equivalence:** a graph containing only a linear `Source → Effect(s) → Output` renders byte-identical RGBA8 frames to the same clip's default chain on the GPU path. This is the anti-duplication proof.
16. Forensic dump of a graph frame contains the compiled ids and the executor consumes it without validation errors.
17. CPU-only machine: a graph project produces the documented explicit refusal (test asserts the error, not a silently different image).
18. Cancellation mid-compile returns `Ok(None)` from the cancellable pipeline (`pipeline.rs:1118-1133`).

### E8.3b Performance acceptance

19. Graph compile ≤ 1 ms for 32 nodes on the reference machine (measure with the existing timing harness; no build was run for this blueprint, so this is a target, not a measurement).
20. Peak live textures for a 32-node 1080p RGBA8 graph ≤ node budget × texture size; pool stays at its 64 MB ceiling and evicts rather than grows (`core.rs:346-417`).

### E8.4 Acceptance gate for v1

- All unit/reducer tests pass.
- Test 15 passes on GPU.
- Test 17 passes with no GPU adapter.
- No golden render-graph fixture changes for projects without graphs (byte-identical `golden_fixtures.rs` output).
- No CPU-only effect can be placed in a graph in the UI (validated at edit time and compile).

---

## Unresolved decisions

| # | Decision | Options | Evidence | Recommendation |
|---|---|---|---|---|
| U-1 | Where the graph document lives | (a) `Clip.details.compositeGraph` JSON; (b) typed `Project.graphs` + `details.graphId`; (c) typed `Clip.composite_graph` | details is untyped for TS parity (`model.rs:141`); VCS merges clips as units (`vcs/adapter/clip.rs:107`); preview hashes details (`deps.rs:657-660`) | **(a) for v1** (fast, cache-correct, TS-parity-safe), promote to (b) when VCS needs fine-grained merge |
| U-2 | Whether the user graph is clip-local or sequence-level | clip-local; sequence-level; both | Builder is clip-centric (`builder.rs:78-357`); sequence-level would need a post-composite attach point | **clip-local v1**, sequence-level later |
| U-3 | CPU behaviour | (a) refuse explicitly; (b) CPU graph interpreter reusing CPU primitives; (c) silently ignore | CPU renderer ignores the graph today (`pipeline.rs:1283-1292`) | **(a) for v1**, (b) as phase 3; (c) is forbidden |
| U-4 | Compiled node id format | `ug:{graph}:{node}`; UUIDs; keep `__node_N` | `builder.rs:63-69` | **`ug:{graph}:{node}`** |
| U-5 | Effect node granularity | one effect per node; an ordered stack per node | `EffectStack` already holds a `Vec` (`types.rs:230-234`) | **stack per node** (fewer nodes, reuses existing semantics) |
| U-6 | Keyframing graph parameters | none in v1; generic track path `graph.{graphId}.{nodeId}.{param}` | Keyframe paths exist for effects (`evaluation/src/effect_eval/bridges.rs:207-236`) | **none in v1**, then the generic path |
| U-7 | Whether graph edits need a VCS adapter | yes; no (treat as opaque details) | 17 adapters own fields (`octavius-vcs/src/adapter/`) | Decide with U-1: (a) needs none, (b) needs one |
| U-8 | Whether `RenderGraph` gains `Deserialize` | yes for tooling; no | `types.rs:75,139` | **yes, test-only feature** for golden round-trips, not for persistence |
| U-9 | Graph UI scope | panel with nodes/edges/inspector; modal; floating | no UI exists | **dockable panel**, consistent with existing panels |
| U-10 | Whether the graph may reference another graph (sub-graph) | yes later; no v1 | nothing exists | **no v1** |

## Open evidence gaps

1. The snapshot producer's treatment of a new `Project` field was not inspected end to end; `ProjectState` is assembled in `snapshot/project_state.rs`, but the TS-side snapshot writer was out of scope. Class: NOT TESTED.
2. The exact TS mirror obligations for a new model field were not audited; draft 02 documents the TS↔Rust reducer duplication (`dispatch-facade.ts:32-41`). Class: INFERRED.
3. No cycle-detection test exists in `render-graph/tests` today (grep for `cycle` returned 0). The validation code exists (`validate.rs:416-473`) but is unproven by tests. Class: NOT TESTED.
4. Whether the executor's `outputs` map can be pruned earlier than end-of-frame is an optimisation question; the current code keeps every node texture until frame end (`core.rs:269-305`). Class: VERIFIED behaviour, performance impact unmeasured.
