# G9 Decision Request — Text & Subtitle

For the state-machinery owner. Prepared 2026-12-07 by the Text & Subtitle workstream.
Status: **INVESTIGATION COMPLETE — INTEGRATION BLOCKED BY G9.** No shared file was modified.

Each item states the question, the current evidence, the options and this workstream's recommendation. Only the owner can accept or reject them.

## 1. Canonical owner of text/caption state

- **Question:** Is the canonical text/caption state the `clip.details` namespace in `Project`, a new namespaced field, or `Project.captions`?
- **Evidence:** `Clip.details` is `serde_json::Value` (`octavius-core/src/model.rs:141`) and holds all caption styling; `Project.captions` exists (`model.rs:1086`) with a validating `CaptionAdapter` but **no editor writer**; `CaptionAdapter` owns only `project.captions` and `TextAdapter` only three detail keys.
- **Options:** (a) caption namespace inside `clip.details`; (b) typed field on `Project`; (c) extend `Project.captions`.
- **Recommendation:** (a) with a schema version, because it preserves timeline identity and existing project compatibility; (c) would create a third store for timeline-linked captions.

## 2. Where WordId and LineId persist

- **Question:** Which serialized structure carries stable word/line ids?
- **Evidence:** `details.words[]` has no id and 21 override maps are index-keyed; the migration helper is tested but unwired.
- **Recommendation:** ids on `details.words[]` entries, with index maps migrated to id-keyed overrides; unmatched legacy entries preserved under `legacyWordOverrides`.

## 3. Command variants and transaction semantics

- **Question:** Which caption operations become `EditorCommand` variants, and how is one gesture one undo entry?
- **Evidence:** the facade already supports single and ordered batch dispatch with native rollback (`bridge/dispatch-facade.ts:203-411`); legacy preset/regroup still uses `LAYER_DELETE` + `ADD_ITEMS`.
- **Recommendation:** add semantic variants (`caption.applyTemplate`, `caption.regroup`, `caption.split/merge/move/trim`, `wordOverride.set`) and require all caption gestures to use `dispatchEditorCommands`.

## 4. Undo authority

- **Question:** Confirm Rust is the sole undo authority under native authority, with TS history preview-only.
- **Evidence:** already stated and implemented in `dispatch-facade.ts:223-231`.
- **Recommendation:** confirm as-is; caption work will not create a second history.

## 5. Validation in the publication gate

- **Question:** Which hook lets caption validation run in the publication gate?
- **Evidence:** `CaptionAdapter::validate` and `TextAdapter::validate` exist but only cover their owned paths; export validators check 6 of 21 word maps.
- **Recommendation:** expose one schema-derived validator to the gate; fail closed on `Error`, warn on `Warning`.

## 6. Keyframe and caption identity

- **Question:** How do keyframe property paths map onto migrated caption properties?
- **Evidence:** `KEYFRAME_PROPERTY_ALIASES` exists in the export types; keyframes are stored outside details by clip+property.
- **Recommendation:** publish a canonical alias table before any details key is renamed; migration must not orphan keyframes.

## 7. Revision and acknowledgement contract

- **Question:** After a caption batch commits, how does the optimistic TS preview reconcile?
- **Evidence:** a native decline publishes no event and is reconciled by re-reading truth (`dispatch-facade.ts:121-127, 247-274`).
- **Recommendation:** reuse the existing decline/reconcile path; return the committed revision to batch callers.

## 8. DTO synchronization

- **Question:** How do Rust caption types reach TypeScript?
- **Evidence:** current types are handwritten and untyped (`details: Record<string, unknown>`).
- **Recommendation:** generate TS DTOs from the Rust schema (or a checked-in contract with a conformance test), owned by the state workstream.

## 9. Preview and snapshot contract ownership

- **Question:** Who owns `snapshot-validator` and the `TextRenderIR` input contract?
- **Evidence:** both are shared between the editor preview and the native export runtime.
- **Recommendation:** the native-render workstream owns the IR; this workstream supplies caption fixtures and parity tests.

## 10. Acceptance boundary for the first integration

- **Question:** What proves G9 integration is complete?
- **Recommendation:** one caption surviving `Create → Edit → Reorder words → Split → Merge → Undo → Redo → Save → Reopen` with stable ids, preserved overrides and semantic equivalence, plus a Rust test run in a quiet environment.

## What this workstream will do once the owner answers

1. Freeze the approved contract in `ARCHITECTURE.md`.
2. Implement the caption-domain adapter behind dual-read.
3. Migrate one vertical slice with semantic-preservation tests.
4. Establish preview/export parity on the same fixture.
5. Leave legacy representations readable and recoverable throughout.

Until then: no shared-state edits, no competing model, no speculative implementation.
