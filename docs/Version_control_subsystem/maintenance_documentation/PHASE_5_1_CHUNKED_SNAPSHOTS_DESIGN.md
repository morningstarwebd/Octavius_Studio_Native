# Octavius Studio VCS — Phase 5: Chunked Snapshots & Manifests — Design

**Status:** approved-scope design for Phase 5.1 (the directive authorizes Phase 5). Date 2026-11-09. HEAD `189f806e`.

---

## 1. Problem statement

Every save today rewrites the whole canonical snapshot as one compressed object. A one-frame clip move, a single keyframe tangent tweak — all pay full-project serialization, hashing and disk write amplification. Phase 5 requires dedup at tiny-edit granularity without changing snapshot identity semantics, historical readability or crash recovery.

## 2. Chunk boundaries

**Section-granularity chunks from the canonical project envelope.**

The canonical serialization (`canonicalize_project`) is sorted-key compact JSON with non-user keys removed for transient UI. Its root is a JSON object keyed by project collections (`sequences`, `tracks`, `clips`, `media_assets`, `timeline_markers`, `fonts`, `uploads`, `folders`, `captions`, `effects`, `keyframes`, `keyframes_by_clip`, `background`, `global_grading`, `ui`, `version`, `id`, `name`, `rootSequenceId`, `assets`, `markers` (legacy), `keyframes` (legacy), `show_upload_modal`, `view_timeline`, `transitions`).

Chunks = one blob per **root-level key** (i.e. per `<root-key>` value-tree), so a one-clip-value change affects only the `clips` chunk.

- Chunk bytes: `serde_json::to_vec(&sub_value)` (no indentation; serde derives exact key order from the same BTreeMap route as canonical).
- Chunk identity: `sha256` (hex) of the RAW chunk bytes (pre-compression). Compression is a storage detail: chunks stored gzip-compressed like snapshot payloads; verification happens on the decoded canonical bytes, never on compressed blobs.
- **No content-defined sub-file CDC** (rolling hash) — deliberately rejected this phase: it adds probabilistic edge cases and machinery for marginal gains at project scale (hundreds of MiB max). Whole-key chunks are the natural, stable granularity for editing workloads (each section edits locally most of the time; when a section changes, all of it is rewritten — that is still O(edited section), not O(project)).

## 3. Object identity & manifest format

Two object families:

1. `objects/chunks/<chunk_sha256>` — gzip-compressed chunk bytes, content-addressed, verified on read (64-hex lowercase names; path-contained; bounded).
2. `objects/snapshot-manifests/<snapshot_content_sha256>.json` — the snapshot manifest (identity = the SAME sha256 that identifies the legacy SnapshotObject; commit references `snapshot_id` are UNCHANGED):

```json
{
  "format": "octavius.snapshot-manifest",
  "schema_version": 1,
  "content_sha256": "<64-hex>",
  "application_version": "0.1.0",
  "created_at": 1731543600000,
  "total_uncompressed_bytes": 123456,
  "entries": [
    { "key": "clips", "sha256": "<64-hex>", "uncompressed_bytes": 99999, "compressed_bytes": 11111 }
  ]
}
```

Entries sorted by `key`. Root envelope framing (outer braces/commas/colons) is implicitly rebuilt from the sorted key set — the writer must reproduce exactly the canonical byte stream; see §5 verification. `rootSequenceId` order of keys is irrelevant to correctness of parse (deterministic reconstruction path).

## 4. Reuse strategy

- Save path: `save_version`/`save_merge_commit`/`delta_apply` build chunks → look up `objects/chunks/<hash>` existence → write only NEW/absent chunks → write manifest last. Unchanged sections are never rewritten; disk growth per tiny edit ≈ size of the edited section + manifest + commit/summary objects.
- Restoration never rewrites chunks (chunks are immutable).
- Manifest writes are idempotent (same content ⇒ same bytes ⇒ content-addressable, overwrite-safe via atomic rename).

## 5. Reconstruction & verification (and why this design is allowed to exist)

Read path (`read_snapshot(hash)`):
1. If manifest exists → bounded read + structural checks (bounded sizes, all keys sorted `key`, count ≥ 1) → for each entry: bounded chunk read → sha256 verify (mismatch → typed `IntegrityViolation`) → decompress bounded verify.
2. Rebuild the project: parse each chunk's value back as `serde_json::Value`, merge into a root map from chunk key/order (the manifest's entries are key-sorted; the reconstruction path re-sorts keys through `sort_json_value`, the same deterministic algorithm the canonical writer uses — no whitespace) → bytes must SHA-256 into `<snapshot hash>` — if not → typed integrity read error (`ObjectReadError::IntegrityViolation` from the reader), never a published/replayed garbled project.
3. Return a synthetic in-memory `SnapshotObject` for the reconstructed bytes (all existing call sites — `decode_project`, gate validation, `.octavius` export — unchanged).
4. No manifest exists → legacy single-payload path unchanged (pre-5.1 snapshots read forever).

Write path (new saves) performs the **same reconstruction round-trip before publishing**: build chunks → reconstruct → verify bytes ≡ canonical bytes → write chunks (missing only) → write manifest. Any divergence → fall back to writing the legacy single-payload snapshot object (and NOTHING else) for that save. The chooser rule is: **legacy is the invariant; chunked is the optimization** — never a save failure attributable to the chunking layer, never a silently different project.

## 6. Migration / backward compatibility

- No repository-format migration required or performed. Legacy SnapshotObjects stay authoritative historical evidence (their `content_sha256` equals the reconstruction hash — audits can cross-check any historical snapshot byte-identically via both paths forever).
- New saves write chunked storage atomically; old snapshots remain readable by fallthrough. No field removal; commit and snapshot v1/v2 envelopes are untouched; the manifest is a NEW object type, not a format replacement.
- A rollback is just "writer stops": readers never depend on chunked writes to read pre-5.1 history.

## 7. Crash-recovery behavior

- Writer order: chunks first (atomic rename from temp), manifest LAST (atomic rename of temp file). Crash before manifest = legacy-style miss → the snapshot never existed for readers (save caller already gets a hard error; the active project is untouched).
- Chunk read/verify failures during reconstruction → typed errors, not panics; the recovery path (`transaction` journals) re-drives failed saves; a failed save never publishes.
- Lost chunks for unreachable manifests (e.g. interrupted GC window) — GC only deletes chunks after confirming no manifest references them AND no transaction/lease records reference the manifests; dry-run + explicit reporting first (§5.3 directive).
- No power-loss guarantees claimed beyond the existing crash-safe transaction discipline (journals + fsync + atomic rename).

## 8. What is NOT in this phase

- No global chunk pool repack/compaction; no deltas; no zstd switch; no history-writing changes (commits reference snapshot hashes exactly as today).
- 5.2 (indexing/pagination), 5.3 (GC), 5.4 (benchmarks) are separate milestones of Phase 5.
