# PA-12 command universe inventory

Generated from source at HEAD `0402ce46d`.

## Sources and method

- Rust command enum: `rust/engine/crates/octavius-core/src/commands.rs` (118 variants).
- Wire names: enum variants normalized to SCREAMING_SNAKE, verified to agree with `command_registry.rs` (0 mismatches).
- TypeScript command union: `apps/editor-ui/src/features/editor/engine/engine-core/commands.ts` (95 variants).

## Counts

| Set | Count |
|---|---|
| Rust commands | 118 |
| TypeScript commands | 95 |
| Common | 94 |
| Rust-only | 24 |
| TypeScript-only | 1 |

## TypeScript-only

- `SET_SCENE_MOVEABLE_REF`

## Rust-only

- `COPY_SELECTION`
- `CUT_SELECTION`
- `EFFECT_COPY`
- `EFFECT_COPY_ALL`
- `EFFECT_PASTE`
- `KEYFRAME_ADD`
- `KEYFRAME_MOVE`
- `KEYFRAME_REMOVE`
- `KEYFRAME_UPDATE`
- `MASK_ADD`
- `MASK_ASSET_CREATE`
- `MASK_ASSET_DELETE`
- `MASK_ASSET_DUPLICATE`
- `MASK_ASSET_LINK`
- `MASK_ASSET_UNLINK`
- `MASK_ASSET_UPDATE`
- `MASK_REMOVE`
- `MASK_UPDATE`
- `OVERWRITE_CLIP`
- `PASTE_AT_PLAYHEAD`
- `ROLL_CLIP`
- `SHAPE_ADD`
- `SLIDE_CLIP`
- `SLIP_CLIP`

## Disposition rules

- A command in both sets is *common* and belongs in the parity universe once its semantics are classified.
- A Rust-only command is *intentionally asymmetric* unless the UI advertises it; each needs a recorded disposition.
- The only TypeScript-only command is `SET_SCENE_MOVEABLE_REF`, whose field the parity comparator currently ignores - a documented blind spot that must be resolved (W1-C).

