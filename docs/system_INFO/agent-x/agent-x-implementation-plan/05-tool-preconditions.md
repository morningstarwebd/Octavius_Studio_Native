# 05 — Tool Preconditions (field classes + per-tool fixes)

## 5.1 Field-class system (locked)

Every agent tool classifies each input once, in `capability-map.ts`
metadata (`fieldClasses`), enforced by `tools/preconditions.ts`:

```text
required        must be present; else NEEDS_INPUT (no derivation allowed)
optional        may be omitted; omission is a valid complete call
auto-derivable  omit only if exactly one safe derivation exists
                (single selection, single compatible track, resolved default);
                else NEEDS_INPUT
user-choice     the agent must never invent it; missing → NEEDS_INPUT + question
```

`user-choice` does NOT mean "render a UI control". It means
"ask the human in natural language" (see 01/04).

Helper (`tools/preconditions.ts`, new):

```ts
export type FieldClass = "required" | "optional" | "auto-derivable" | "user-choice";
export function needsInput(value: unknown, cls: FieldClass, derivable: boolean): boolean {
  if (cls === "user-choice" && value == null) return true;
  if (cls === "required" && value == null) return true;
  if (cls === "auto-derivable" && value == null && !derivable) return true;
  return false;
}
```

## 5.2 `remove_silence` / `analyze_silence` (P1 — silent-default bug)

Verified: `tools/ai-tools.ts:111-158`

```ts
mode: z.enum(INTENSITIES).optional()          // optional in schema
(mode ?? "balanced") as AnalysisMode          // silent default at :133-137
return { ok:true, clipId, … }                 // no verified/changed
```

Slash `slash-commands.ts:169-172` cannot pass `mode` at all.

Locked fix (`tools/ai-tools.ts`):

```ts
// schema stays optional on the wire (compat), enforcement moves to execute:
execute: async ({ clipId, mode }) => {
  const r = resolveClipStrict(clipId);
  if (r.status === "ambiguous") return resolutionError(r, "clips");
  if (!r.match) return { ok: false, error: "Clip not found. Select a clip or name one." };
  if (mode == null)
    return needsInputResult({ tool: "remove_silence", kind: "clarification",
      resolved: { clipId: r.match.id }, missing: ["mode"],
      question: "How aggressively should I remove silence?",
      choices: ["conservative", "balanced", "aggressive"] });
  // … existing analyze + applyAutoCutSilence …
  return { ok: true, verified: true, changed: true,
           clipId: clip.id, mode, removedMs, cutCount, finalDurationMs };
}
```

Field classes: `clipId: auto-derivable` (exactly-one-selected else ask),
`mode: user-choice`. Same for `analyze_silence`. Extend slash parser to
accept `/silence aggressive [clip-ref]`; bare `/silence` → PendingTask.

## 5.3 Timeline placement (P1 — optional track/time → structured placement)

Verified: `tools/browser-tools.ts:361-392` —
`downloadId` required; `targetTrackId?/dropTimeMs?/expectedRevision?`
optional at Zod, client (`browser-agent-client.ts:200-211`), and Rust
(`lib.rs:1575-1655`, `PROJECT_REVISION_STALE` guard intact).

Locked contract: the tool's structured input does not contain the user's
raw phrase, so the **LLM converts natural-language placement into a
structured `placement` field before execution**, and the executor resolves
that value deterministically (it never parses "at end" itself).

```ts
// browser_add_to_timeline input (wire-compat: new fields optional on input,
// required by the time execute() runs unless NEEDS_INPUT fires)
{
  downloadId: string;                    // required, opaque id
  targetTrackId?: string;                // explicit V-track
  placement: "playhead" | "end" | "time";// LLM-normalised from user language
  dropTimeMs?: number;                   // required iff placement === "time"
  expectedRevision?: number;             // OCC guard only
}
```

Examples of the LLM normalisation (not executor parsing):

```ts
"Put it on V2 at the end." → { downloadId, targetTrackId: "V2", placement: "end" }
"Put it on V2 at 10 seconds." → { downloadId, targetTrackId: "V2", placement: "time", dropTimeMs: 10000 }
"Put it at the playhead." → { downloadId, targetTrackId: <resolved>, placement: "playhead" }
```

Executor resolution in `execute`, before the native call:

```text
targetTrackId: explicit → use it
  else if exactly one compatible video track → use it
  else → NEEDS_INPUT (kind=selection, choices=candidate track ids)

placement: "time" + dropTimeMs → use dropTimeMs
  "playhead" → resolve live playhead at execute-time
  "end" → resolve target-track end at execute-time
  missing → NEEDS_INPUT (kind=clarification, missing=[placement])
```

Known-complete calls ("Put it on V2 at the end", "V2 at 10 seconds") ask
nothing. `expectedRevision` stays OCC-only. Verification re-reads
`trackId` + resolved `from` (see 07.3).

## 5.4 Media ambiguity (P1 — "not found" vs candidate list)

Verified: `tools/resolve.ts:86-114` — `resolveUploadStrict()` with no ref
falls to `resolveSelectedUpload()` then `{status:"none"}` → tools return
"Media asset not found."

Locked: when `ref == null`, no usable selection, and N uploads/assets exist:

```ts
return { status: "ambiguous", match: null,
         candidates: allUploads.slice(0, 10).map(u => ({ id: u.id, name: u.fileName })) };
```

→ tool returns NEEDS_INPUT `kind=selection` ("I found three video files.
Which one should I use?"). Selection fallback only when exactly one
selected upload exists. Same treatment for bridged `mediaAssets` via
`resolveMediaStrict` (`resolve.ts:161-171`).

Also note: `resolveByName` fuzzy is `includes()`-only (`resolve.ts:41-61`) —
no typo tolerance. Acceptable for lock; do not add Levenshtein in this plan.

## 5.5 Transcription (stale description + enum mismatch — must fix before lock)

Verified:

- Tool `tools/ai-tools.ts:21-67`: claims "routes through agent provider …
  otherwise caption backend".
- Reality `ai/utils/transcribe.ts:48-274`: Route 1 retired (`:70-80`, vault
  credential cannot leave Rust); always caption-backend
  (`ensureBackendRunning` → `POST ${BASE_URL}${JOBS}` → poll ≤200×1.5s →
  `/segments` → `generateCaptions` → optional S-track write). Defaults
  `wordsPerLine=1, intensity=medium, language=en`.
- Enum mismatch: transcribe `light|medium|aggressive`
  (`ai-tools.ts:17`) vs silence `conservative|balanced|aggressive` (`:15`).
- Starter `editor/utils/caption-backend.ts:16-59`; constants `@/constants/api`.

Locked fixes:

1. Rewrite `transcribe_media` description to describe what exists:
   "Transcribes via the local caption backend (spawns automatically); writes
   word-level captions; set applyToTimeline=true to place on subtitle track."
2. Unify or explicitly map intensity enums (rename transcribe to
   `conservative|balanced|aggressive` or document mapping; update prompt +
   tests).
3. Field classes: `file: auto-derivable` (single asset / selection else ask),
   `language` rule (locked refinement):
   `explicitly given → use it; confidently auto-detectable → use detection;
   otherwise → ask` (do not blindly default Hindi speech to `en`),
   `wordsPerLine/intensity/applyToTimeline: optional`.
4. Long-file poll (~5 min cap) has no abort wiring — wire `abortSignal`
   through `executeEditorTool` (`run-tool.ts:91-93`) or document limit.
