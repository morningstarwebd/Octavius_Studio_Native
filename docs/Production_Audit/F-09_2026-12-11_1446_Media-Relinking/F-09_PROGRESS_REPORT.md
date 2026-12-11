# F-09 Progress Report — User-Facing Media Relinking

| Field | Value |
|---|---|
| Implementation | F-09 |
| Date | 2026-12-11 |
| Report created | 2026-12-11 14:46:49 +05:30 (IST) |
| Status | **Source-fixed · Unit-tested (executed) · Not runtime-qualified** (no live-shell relink run) |
| Next step | Awaiting review. F-03 not started. |

## 1. Was the original finding confirmed? — Partially; refined

**Confirmed absent:** any user-facing recovery when an imported file moves or
disappears after import. **Not absent:** the underlying machinery — boot-time
adoption (`bridge/media-reconciliation.ts`), identity rules, probe/import
endpoints, and facade commands all existed. The missing piece was exactly
the user workflow on top of them.

## 2. Phase 1 findings (actual state before fix)

1. **Records:** upload rows (`UploadedFile`: stable `id`, `nativePath`,
   `objectUrl`, fileName…) + `MediaAsset` registry (same id for adopted rows,
   `nativePath`, storageMode, contentHash) + clips referencing via
   `assetId` + `details.src/nativePath`.
2. **Missing detection:** none proactive. Primitives existed —
   `octavius_probe_media` returns probe errors as data; render-time
   `resolve_media_source` fails to a blank clip — but nothing surfaced
   "missing" in the UI; a moved file just rendered black.
3. **UI:** project-panel context menus offered only Add/Move/Remove. No
   missing badge, no relink action anywhere.
4. **Native support:** `pickMedia` (dialog), `probeMedia`, `importMedia`
   (content-addressed copy or linked registration) + facade commands
   `UPDATE_UPLOAD` / `ADD_MEDIA_ASSET` (replace-in-place by id) /
   `UPDATE_DETAILS` already support path replacement with identity
   preservation — adoption uses exactly this path at boot.
5. **Single vs directory:** single-file adoption existed; directory-wide
   match-by-filename did not (and is unsafe — see §5).
6. **Identity:** adoption's rule (asset id = row id) already preserves clip
   references; relink reuses it verbatim.

## 3. Implemented workflow (narrowest complete path)

`bridge/media-reconciliation.ts`:

- `findMissingUploads(client?)` — probes every row's resolved source path;
  ids with probe errors are "missing". Path-less web rows skipped; IPC
  probe failure treated as unknown, never as missing evidence.
- `relinkUploadMedia(uploadId, replacementPath, deps?)`:
  1. Row must exist; replacement non-empty.
  2. **Gate 1 (no dispatch):** `probeMedia(replacement)` must succeed.
  3. **Gate 2 (no dispatch):** `importMedia(replacement)` must succeed and
     return the stored path (managed copy or linked registration).
  4. `UPDATE_UPLOAD` dispatch (checked): row names stored copy, persisted.
  5. `ADD_MEDIA_ASSET` dispatch (checked): registry record replaced in place
     under the **row id**, with replacement's probed metadata.
  6. Clips referencing the old path/url re-pointed via `UPDATE_DETAILS`
     (checked per clip; failures named in `skipped`, overall `ok:false`).
  Returns `{ok, reason?, relinkedClips, skipped}` — clear success/failure,
  no silent filename matching anywhere (user picks each replacement).

`panels/project-panel.tsx`: missing-media probe effect (shell-only,
re-probes on upload-set/path changes) → red **Missing** badge (list row +
grid caption) → context-menu **Relink media…** (both views, incl. folders)
→ native picker → `relinkUploadMedia` → sonner success/error toast.
Picker cancellation is silent. No panel redesign; no new state authority
(all writes via existing facade commands; Rust store remains authoritative).

Directory relinking: **assessed, not implemented** — would require
filename-similarity matching, which silently substitutes wrong files when
names collide; brief forbids it without explicit confirmation design.
Recorded as residual.

## 4. Tests and results (attempt log)

| # | Attempt | Result |
|---|---|---|
| 1 | Phase-1 investigation (records, detection, UI, commands, identity) | Finding refined: machinery exists, workflow absent |
| 2 | Implement `findMissingUploads` + `relinkUploadMedia` + panel wiring | Complete |
| 3 | Add 7 focused tests (`tests/media-relink-f09.test.ts`, real engine store + fake client/facade-shaped dispatch) | — |
| 4 | Run F-09 tests | 6/7 — assertion expected `UPDATE_DETAILS`; actual emitted type is `UPDATE_CLIP` (test-side fix) |
| 5 | Fix assertion, rerun F-09 + existing reconciliation suites | **28/28 pass** (7 new + 21 existing) |
| 6 | `npx tsc --noEmit` | **exit 0** |

**Total attempts: 6.**

Coverage vs brief: missing represented (`findMissingUploads`, blob rows
excluded) ✓ · successful relink updates intended reference ✓ · clips/timeline
references intact (display/trim/assetId asserted) ✓ · invalid replacement
rejected pre-dispatch, state byte-identical ✓ · import failure → zero
dispatches, state unchanged ✓ · native `false` stops before clip re-pointing ✓ ·
multi-asset isolation ✓ · valid references untouched ✓ · unknown id fails
clean ✓.

## 5. Blocked tests

None blocked. No live-shell run was performed (picker/dialog + real
ffprobe/import against real files not exercised) — see qualification.

## 6. Residual limitations / unimplemented cases

1. **Directory-based relinking not implemented** (deliberate — §3). Users
   relink files one by one; acceptable MVP per brief's safety constraint.
2. **Mid-sequence native failure window:** if `ADD_MEDIA_ASSET` is declined
   after `UPDATE_UPLOAD` lands, row/registry briefly disagree and clips are
   (correctly) not re-pointed; retrying the same replacement is safe
   (content-addressed import) and recovers. Gates 1–2 make this unreachable
   for bad paths — only live IPC/reducer failures land here.
3. **Clip re-point is per-clip**: a declined clip (named in `skipped`,
   `ok:false` with `clip-repoint-failed`) can be retried by re-running
   relink with the same file; already-repointed clips match by stored
   keys and are skipped naturally on retry.
4. **Linked (≥2 GiB) replacements** keep `storageMode:"linked"` semantics
   from the import result; the row then names the external replacement
   path (same as adoption's linked steady state).
5. **Missing detection is probe-on-panel-open/change**, not continuous
   filesystem watching: a file deleted while the panel sits open surfaces
   on next upload-set change/reload, or at render time as before.
6. Replacement with different content/duration: metadata re-resolves from
   the replacement (probe/import), but clip trim windows are preserved
   verbatim — a shorter replacement can leave trims beyond EOF for the
   evaluator's existing clamps to handle (pre-existing behaviour).

## 7. Qualification status

**Source-fixed · Unit-tested (executed: 7/7 new + 21/21 existing
reconciliation suites; tsc clean) · NOT runtime-qualified** (no live-shell
pick/probe/import/relink run; no real missing-file recovery exercised
end-to-end). Not release-qualified.

**Stopping here. F-03 not started, pending review.**
