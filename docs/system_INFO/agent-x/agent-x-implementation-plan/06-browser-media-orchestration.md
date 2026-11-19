# 06 — Browser + Media Orchestration (semantic routing, thin layer)

## 6.1 Semantic routing (v2 correction — not the literal word "browser")

v1 proposed: mention "browser" → `deep_browser`, else fast API path. **Rejected.**
The user's example — "Find me some video clip of a scenic city sunset
skyline" — contains no word "browser" yet wants visible browser research.

Verified split (`tools/web-search-tools.ts:21-31`,
`tools/media-search-tools.ts:182-296`, `tools/browser-tools.ts:19-393`,
planner `:393-426`):

- `web_search` → compact info/sites/docs search (`octavius_web_search`).
- `search_media` (+ `preview/get_media_details/download_and_import`) →
  fast structured Pexels-only stock flow, no visible browser.
- `browser_*` (24 tools) → visible owned-Chromium session via
  `browserService` → `invokeNative("octavius_browser_command", …)`.

Locked policy (intent-based, planner + prompt together):

```text
"find me stock footage"        → media search (fast provider)
"find me footage online"       → browser research
"search YouTube for …"         → browser research
"look for this on the web"     → browser research
"find a video of …" (generic)  → AGENT DECIDES: structured provider vs
                                 visible browser, based on specificity,
                                 licensing cues, and whether results need
                                 human-visible inspection
explicit URL / "open this site"→ browser
```

Planner change (`capability-planner.ts:393-407`): grant `deep_browser`
when intent signals external research needing inspection (site/page/URL,
platform names like YouTube, "online/on the web", download-from cues),
not merely the token "browser". Keep `media` for stock-intent cues
(stock/b-roll/footage/4k/drone + retrieval verbs, `:265-309`). Both may be
granted; the LLM chooses within the grant. Update `SYSTEM_PROMPT` with the
two-path description:

```text
Fast structured media: search_media … . Human-visible research:
browser_open → navigate → observe → click/type → observe → download →
import → add_to_timeline. Prefer browser when the user names a site,
says "online/on the web", or the choice needs visual inspection.
```

Slash forces the path explicitly: `/footage …` → `search_media`,
`/browser …` → `browser_navigate` and friends
(`slash-commands.ts:321-328,416` extended).

## 6.2 Thin orchestration (no mega-tool)

Locked chain (existing primitives only):

```text
browser_open → browser_navigate(search URL) → browser_observe
→ browser_click / browser_type → browser_observe → candidate extraction
→ show result cards (agent NL) → user "second one" (PendingTask selection,
   stored candidates + pageStateId) → click → fresh observation
→ browser_authorize_action(download) if needed → browser_download
   (opaque downloadId, never paths; auto-authorizes at browser-tools.ts:327-332)
→ browser_import(downloadId) → media asset appears → verify
→ browser_add_to_timeline(downloadId, track, placement) — structured
   `placement: "playhead" | "end" | "time"` + `dropTimeMs` iff `"time"`
   (LLM normalises user language; executor resolves deterministically, 05.3)
   → verify placement
```

Do NOT add `search_and_download_and_import_video()`. If a helper file is
wanted (`tools/browser-media-tools.ts`), it contains only the recipe +
card format + freshness rule, calling the same `browser_*` tools.

Freshness rules (already in runtime, keep enforcing):

- Semantic element ids + `pageStateId` required; stale refs rejected
  (`browser-tools.ts:103-134`, `browser-agent-client.ts:162-171`,
  `adapter.mjs:108-116`, `index.mjs:79-96` → `STALE_ELEMENT`).
- `resume` bumps `pageState` forcing fresh `observe` (`adapter.mjs:269-272`).

## 6.3 Browser runtime: internals rewritten (2026-10)

**Status correction.** This section previously read "settled (no rewrite)" and
`00-overview.md` listed "browser-agent-runtime rewrite" as a locked non-goal.
Both were true when written and are no longer. The runtime's *internals* have
since been rebuilt; the three invariants that non-goal was protecting all
survive unchanged, and they are the reason the rewrite was safe to do:

- **One owned Chromium, one profile, one session.** Unchanged, and now
  test-locked: exactly one `--user-data-dir` site and one launch path
  (`chromium::resolve`).
- **Agent X is the only reasoner.** Unchanged, and now structural rather than
  conventional: `perception/**` and `session/**` contain no model client, no
  `fetch` and no network import, asserted by
  `browser-perception-contract.test.ts`.
- **Local, no API key, extraction read-only.** Unchanged, and still asserted:
  `research.rs` contains no `Page.navigate`, no `Input.dispatch`, no `.click(`
  and no `document.querySelector`.

What changed, and why the old status was wrong rather than merely stale:

1. The transport was single-target. `Target.attachToTarget` was never called, so
   every tab after the first silently read tab 1 and multi-tab was fiction.
2. Input was synthetic. `n.click()` bypassed hit-testing, overlays and z-order,
   so a click landed on what the DOM said was there rather than what a human
   would have hit. Now real `Input.dispatchMouseEvent`, with a Windows
   `SendInput` ghost cursor behind four mandatory guards.
3. Perception was a string diff, not a model. There is now a typed `PageModel`
   with refs, entities, trust and an identity-aware diff.
4. `protocol.rs` did need the version bump, and took it: v1.2, 36 variants,
   matching a 34-tool surface.

Remaining work, honestly:

1. Live E2E proof: `browser_open -> navigate -> perceive -> click -> verify`
   through Rust worker -> CDP -> Chromium -> observation -> tool result. The chain
   is now implemented in `live_owned_chromium_smoke`; running it needs
   `OCTAVIUS_TEST_LIVE_BROWSER=1` and a staged owned Chromium
   (`pnpm fetch:chromium`).
2. The owned Chromium is not yet staged in this checkout, so the live chain has
   not been executed here.

Structured extraction stays local and read-only: the page source arrives
from the owned Chromium, a dependency-free DOM parse shapes it, and results are
tagged `untrusted-web-content`. It never navigates and makes no network request.
Budgets kept: `MAX_PAGE_SOURCE_BYTES=500k`, `MAX_RESULT_BYTES=50k`, and the
5-call-per-run L3 extraction limit.

## 6.4 Auth (already correct primitives, add state)

Verified: `takeControl/pause/resume` (`browser-tools.ts:206-242`,
`adapter.mjs:269-272`), owner gate blocking agent input while `owner==user`
(`runtime.rs:332-347`), 60s one-time tokens (`runtime.rs:153-163,395-468`,
`permissions.rs:3-9`), UI owner label
(`browser-agent-window.tsx:153,245`, `browser-agent-mount.tsx:71,161-174`).

Locked: login-required download surfaces as `PendingTask kind=auth` +
run state `awaiting-user-auth` (04), agent NL:

```text
Agent encounters login → stops → "Please log in in the browser window,
then tell me to continue" → user take_control → auth → resume →
fresh observe → continue.
```

No `browser_wait_for_user` tool to add (plan-doc mention only); `pause` +
auth pending covers it.
