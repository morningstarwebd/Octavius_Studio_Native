# Agent Capability Analysis — Video Editor AI Agent

## Architecture (how you talk to it)

The agent lives in `video-editor/src/features/editor/ai/`. There are **two input paths that converge on the same 65 tools**:

| Mode | Entry | How it works |
|---|---|---|
| **Natural language** | AI chat panel (`ai-panel.tsx`) | `useAgentChat` (`hooks/use-agent-chat.ts:21`) builds a `ToolLoopAgent` (max 12 steps) driven by an LLM you configure (provider/model in AI settings). The system prompt (`tools/registry.ts:19`) enforces: inspect → act → report, with a strict ambiguity protocol. |
| **Slash commands** | Same panel, `/` prefix | Deterministic aliases (`slash-commands.ts`) that parse locally and call the **same tool, same resolver, same approval policy** — no LLM interpretation. 28 aliases including `undo`/`redo`/`model`/`provider` which bypass tools entirely. |

Both accept natural references like "last clip", "on V1", "at 32s", "the clip after interview" — resolved deterministically by `semantic-resolve`, never guessed. Ambiguity returns candidates and the agent must ask you.

## Tool Registry

`buildEditorTools()` (`tools/registry.ts:128`) merges 15 tool builders:

```
buildProjectTools, buildMediaTools, buildTimelineTools, buildEffectsTools,
buildAITools, buildTextTools, buildTransformTools, buildMarkerTools,
buildTransitionTools, buildControlTools, buildTrackTools, buildCaptionTools,
buildViewTools, buildClipOpsTools, buildProjectOpsTools
```

`capability-map.ts` is the **single source of truth** — every capability maps to a real engine command; the AI invents nothing.

## What you can ask it to do (66 capabilities, all `implemented`)

### Read/inspect (no approval)
- Project summary, media assets, clip/track inspection, clip search
- List 18 available effects, list markers, list transitions

### Transport & view
- `play` `pause` `stop` `go 30s` `step 5` `loop 5s 10s` `zoom fit`
- NL: "play from the start", "zoom to fit"

### Timeline editing
- Add-to-timeline, trim, split/cut, move, duplicate, delete, ripple-delete
- Merge (2 adjacent, same track), unmerge, enable/disable, label color, rename
- Link/unlink clips (move together)
- NL: "cut the interview clip at 1:30", "ripple delete the last clip on V1", "duplicate the intro"

### Track operations
- Add / delete / insert above-below / reorder tracks
- Mute / lock / hide / rename tracks
- NL: "add an audio track", "mute A2"

### Text & captions
- `add_text`, `update_text` (font, size, color, align, weight, gradient, background, stroke, shadow, animation)
- `add_caption` (auto-creates S track), `update_caption` (full styling incl. box, opacity, padding, radius)

### Effects (18) & transitions (104)
- Apply / update / remove with real parameters
- NL: "apply zoom punch to the intro", "add a crossfade between clips 2 and 3"

### Markers
- Add / remove / list / clear
- NL: "mark this moment as hook"

### Media panel
- Import (opens file picker), remove asset
- Folders: create / rename / delete / move media (bulk-capable), rename asset

### AI-powered (backends assumed running)
- **`transcribe_media`** → sends file to the **power-word-detection caption engine** (auto-spawned Python backend via `/api/caption-backend`), word-level captions, `wordsPerLine` / `intensity` / `language`, `applyToTimeline: true` writes straight to the subtitle track. Slash: `/captions`
- **`analyze_silence` / `remove_silence`** → speech-island detection + ripple delete. Slash: `/silence`
- **`export_video`** → MP4 render, `backend: "browser"` (ffmpeg.wasm) or `"native"` (Rust runtime)

### Selection & control
- Select clip / track / all, set playhead, undo / redo (also direct `/undo` `/redo`)

## Slash command reference

```
cut  split  trim  delete  move  duplicate  import  organize  silence  captions
text  effect  transition  marker  play  pause  stop  go  zoom  loop  step
ripple  merge  unmerge  rename  label  enable  export  select-all  track
undo  redo  model  provider  help
```

## Approval-gated actions (confirm a card before it runs)

The registry decides approval — the LLM can never bypass it.

- `delete_clip`, `ripple_delete`, `merge_clips`, `remove_silence`
- `transcribe_media`, `delete_track`
- `import_media`, `remove_media`, `move_media_to_folder`, `delete_folder`
- `remove_effect`, `remove_transition`, `remove_marker`, `clear_markers`
- `export_video`

## Not exposed to the agent (by design)

- `save_project`, `new_project`, `open_project` (ui-only, excluded to avoid surprising writes/destructive resets)
- AI Voice generation and Voice Over panels (`ai-voice.tsx`, `voice-over.tsx`) — UI features, not agent tools

## Known gaps (from the capability map's own notes)

- `set_playhead` doesn't seek the real player (playhead UI only)
- `update_text` missing several fields (fontWeight, textGradient, animation subset)
- `apply_transition` reads a legacy 9-kind list, unit mismatch seconds-vs-ms on duration
- `update_clip_properties` volume is 0–100, crop/adjustment params incomplete

## Bottom line

With backends on, the agent can fully drive editing end-to-end —
**import → arrange → cut → caption (auto-transcribe) → silence-removal → effects/transitions → export** —
via plain English or `/commands`, with every destructive step verified against engine state and gated by approval.

## Key source files

| File | Role |
|---|---|
| `video-editor/src/features/editor/ai/tools/registry.ts` | Tool registry, SYSTEM_PROMPT, MAX_AGENT_STEPS |
| `video-editor/src/features/editor/ai/capability-map.ts` | Single source of truth for capabilities + approval flags |
| `video-editor/src/features/editor/ai/slash-commands.ts` | Deterministic slash-command layer |
| `video-editor/src/features/editor/ai/tools/approval-policy.ts` | APPROVAL_REQUIRED_TOOLS set |
| `video-editor/src/features/editor/ai/tools/semantic-resolve.ts` | Natural-language reference resolution |
| `video-editor/src/features/editor/ai/hooks/use-agent-chat.ts` | ToolLoopAgent + chat wiring |
| `video-editor/src/features/editor/ai/ui/ai-panel.tsx` | Chat UI |
| `video-editor/src/features/editor/utils/caption-backend.ts` | Caption engine (power-word-detection) auto-start |
| `video-editor/src/app/api/caption-backend/route.ts` | Backend spawn route (venv, pip, uvicorn) |
