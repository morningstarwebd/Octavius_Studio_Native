# TS/Rust Operation Parity

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Method:** command arms extracted mechanically from `engine-core/reducer.ts` (`case "..."`) and from the Rust registry strings in `octavius-core/src/command_registry.rs`, then specific operations traced by hand in source. The regex extraction counts *switch arms*, not semantic coverage - a command may be handled elsewhere in TS (delegated helpers), so the set difference is a **lead**, not a verdict.

## 1. Set comparison (executed this session)

```
ts_case_count = 95            rust_registry_strings = 118
in TS reducer, not in Rust registry (1): SET_SCENE_MOVEABLE_REF
in Rust registry, not in TS reducer arms (24):
  COPY_SELECTION, CUT_SELECTION, EFFECT_COPY, EFFECT_COPY_ALL, EFFECT_PASTE,
  KEYFRAME_ADD, KEYFRAME_MOVE, KEYFRAME_REMOVE, KEYFRAME_UPDATE,
  MASK_ADD, MASK_ASSET_CREATE, MASK_ASSET_DELETE, MASK_ASSET_DUPLICATE,
  MASK_ASSET_LINK, MASK_ASSET_UNLINK, MASK_ASSET_UPDATE, MASK_REMOVE, MASK_UPDATE,
  OVERWRITE_CLIP, PASTE_AT_PLAYHEAD, ROLL_CLIP, SHAPE_ADD, SLIDE_CLIP, SLIP_CLIP
```

The TS-only command `SET_SCENE_MOVEABLE_REF` is notable because the parity comparator canonicalises `sceneMoveableRef` away `[package]` - the gate is structurally blind to the one command only TS implements.

## 2. Operation matrix

| Operation | TS implementation | Rust implementation | Semantics equal? | Reconciliation | Parity-script coverage | Evidence |
|---|---|---|---|---|---|---|
| Clip creation | `reducer.ts` arm | `octavius-core` reducer | Not established | Receipt/envelope | Covered | `[package]` |
| Clip deletion | arm | `reducer/clips.rs` | Unknown-id delete differs: Rust returns `true` unconditionally (`clips.rs:8-21`) | Boolean only | Covered | `[package]` + source |
| Clip move | arm | reducer | Not established | Receipt | Covered | `[package]` |
| Trim | arm | `reducer/trim.rs` | Not established | Receipt | Covered (ripple:false) | `[package]` |
| Ripple trim | arm | `trim.rs:206-232` | **Differs**: Rust shifts across locked tracks; TS validates affected clips | Receipt | **Not covered** | Source + `[package]` |
| Ripple delete | arm | `ripple_delete/planner.rs:509-517` | **Differs**: Rust wipes `solo`/`applied_effects`; TS preserves | Receipt | **Not covered** | Source + `[package]` |
| Split | `reducer.ts:866-882` | `reducer/clips.rs:409-412` | **Differs**: `nanoid()` vs `uuid::Uuid::new_v4()` | No id mapping in the response | Covered? Ids not compared | `[package]` + source |
| Undo | arm | `dispatch.rs:570`, `dispatch_fenced.rs:314` | Rust has no batch guard | Fenced undo | Partially | Source |
| Redo | arm | `dispatch.rs:580`, `dispatch_fenced.rs:326` | Same | Fenced redo | Partially | Source |
| Batch gesture | `dispatch-facade.ts:181-192`, `createEditorBatchDispatcher:419` | `dispatch.rs:415-431` | Batch undo corruption in Rust | Receipt per gesture | Not covered | Source |
| Track lock | arm | `reducer/locks.rs:115-147` | Guard scope narrower than mutation scope | Receipt | Not covered | Source |
| Track visibility | arm | `clip_eval.rs:152` (render) | Hidden flag carried, never gated in render | - | Not covered | Source |
| Track solo / applied effects | arm | `planner.rs:509-517` | Rust wipes on ripple delete | Receipt | Comparator drops `solo:false` and empty arrays | Source + `[package]` |
| Mask / keyframe ops | 24 Rust-only commands (see §1) | registry | Not established | Receipt | Not covered | Extracted |
| Compound/merged editing | arm present | render path only | Render defect (D-01) is downstream of state | - | Not covered | Source |

## 3. Where the mirror is authoritative, optimistic or replaced

| Kind | Current mechanism | Evidence |
|---|---|---|
| Optimistic projection | The TS reducer applies the command before native dispatch (`dispatch-facade.ts:232-267`, `reducer.ts:426`) | Source |
| Authoritative reduce | Rust `Store` via `dispatch_fenced` (`dispatch_fenced.rs:193`) | Source |
| Receipt reconciliation | `FencedDispatchResponse` (`native-content-driver.ts:92`) applied by the facade | Source |
| Full snapshot replacement | `ProjectEnvelope` resync (`native-content-driver.ts:415-423`); `replace_project_lifecycle` (`dispatch_fenced.rs:356`) for VCS/restore | Source |
| Not covered by the parity gate | Ripple trim/delete, locks, batch, clipboard, speed/reverse, merged clips | `[package]` |

## 4. What the mirror genuinely needs

Optimistic interaction is legitimate for responsiveness. The unsafe part is the mirror implementing *editing semantics* that Rust also implements with no executed equivalence gate - especially id minting, ripple behaviour and flag preservation.

**Recommendation:** keep the optimistic projection for interactive feedback, but (a) reconcile minted ids from the native receipt, (b) expand the parity script to every semantic the mirror implements, (c) stop dropping fields in the comparator, and (d) for the 24 Rust-only commands, decide explicitly whether TS mirrors them or leaves them native-only - recorded, not accidental.

## 5. Limits of this matrix

- The extraction covers switch arms only; delegated helpers were not exhaustively followed.
- No reducer was executed in this pass; every "differs" row is source-level.
- The TS `reducer.ts` is among the externally modified files - line references must be re-read before editing.
