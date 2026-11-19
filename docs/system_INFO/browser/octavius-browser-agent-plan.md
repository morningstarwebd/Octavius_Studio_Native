# Octavius Web Research Browser — Implementation Plan V1

> Status: **Locked** — D1–D5 confirmed. No Python, no Playwright, no second agent.
> Date: 2026-05-11 | Source: PRD+TRD V1 + codebase analysis (graft) + D1–D5 decisions

---

## 1. Locked Decisions

| ID | Decision | Detail |
|---|---|---|
| **D1** | **Local Node.js+TS Browser Runtime (first-class Browser Agent feature)** | Inside `video-editor/browser-agent-runtime/` as a local Node execution package — not under `src/` and not inside `editor/ai/`. AI at `src/features/editor/ai/tools/browser-tools.ts` calls Browser Agent APIs; `src/features/browser-agent/` owns UI+state+services; `browser-agent-runtime/` owns Chromium/CDP. Next.js owns lifecycle (auto-started via `scripts/dev-stable.js`). |
| **D2** | **JPEG over WebSocket** | CDP `Page.startScreencast` → JPEG frames → WebSocket `:9877` → `LiveBrowserViewport`. Behind `BrowserViewTransport`. Streaming = visual layer only, not remote-desktop. WebRTC is P2 replacement. |
| **D3** | **Native filesystem = master** | `Octavius Projects/<Project>/Assets/{Video,Images,Music,SFX}`. Runtime writes originals there. OPFS = cache/proxy/thumbnail only. Project DB stores `native` ref + metadata; reopen must reconnect. |
| **D4** | **Extend existing `ToolLoopAgent`** | Browser actions are individual tools on the existing agent. No separate planner. Takeover pauses execution; resume forces re-observe. |
| **D5** | **Chromium source: detect → dedicated profile → fallback** | Priority: Edge → Chrome → Brave → other → version-pinned managed Chromium. Always a **dedicated Octavius profile**, never the user's everyday profile. |

### Hard Constraints (18 rules — enforce in review)

1. TypeScript/JavaScript/Node only. No Python, no Playwright, no Selenium, no Chrome Remote Desktop.
2. No fake React browser, no screenshot-only simulation — real Chromium via CDP.
3. Extend `ToolLoopAgent` / `buildEditorTools` / `capability-map` — never replace.
4. `BrowserControlAdapter` hides `chrome-remote-interface`; no CDP leaks into agent/UI.
5. `BrowserViewTransport` hides screencast details; swappable to WebRTC.
6. Dedicated Octavius profile; do not contaminate user's normal browser.
7. User can pause/take over SAME `sessionId`; agent re-observes on resume (mandatory).
8. Auth is user-mediated; never collect/store/log passwords/MFA; never bypass CAPTCHA/DRM/paywall/anti-bot/download restrictions.
9. Downloads require explicit user direction → `browser_download` is `needsApproval`.
10. Assets flow into existing `handleFileUpload → importPipeline` (validate/probe/SHA-256/media-bin).
11. Reuse `sanitizeFilename`, `ImportEventBus` pattern, `ToolApprovalCard`, file-picker bridge pattern, `protocol.ts` hello pattern.
12. Do not create a desktop app; Octavius remains hosted web app.
13. Every new dependency justified against existing stack.
14. Page text = untrusted data, never instruction authority.
15. Activity overlay = operational messages only, never chain-of-thought.
16. Native master + OPFS cache separation is structural, not optional.
17. All browser tools return fresh `BrowserObservation` (OBSERVE→DECIDE→ACT loop).
18. Owner gate in runtime: `owner !== 'agent'` ⇒ reject agent action.

---

## 2. Architecture (final)

```
Existing agent = brain | Browser tools = hands | Chromium = environment | JPEG = eyes

Octavius hosted web app (Next.js, existing)
├── AIEditor panel (existing ai-panel.tsx) — candidate cards, download approvals
├── BrowserAgentWindow (NEW floating popup, editor.tsx beside CropModal)
│     ├── TabStrip / NavigationBar / AddressBar
│     ├── LiveBrowserViewport ◄── JPEG frames ◄─┐ ws://127.0.0.1:9877
│     ├── CursorOverlay (150–450ms moves, 100–300ms pre-click pause)
│     ├── BrowserAgentControls (Pause/Stop/Resume)
│     └── user input when owner=user ───────────►│
├── AgentActivityOverlay
├── browserSessionStore / browserEventStore (zustand) ◄─ WS events ─┐
│                                                                    │
└── ToolLoopAgent ── browser_* tools ──► BrowserControlClient ───────┘
                                         ws://127.0.0.1:9877
                                              ▼
              browser-agent-runtime/ (Node+TS, new workspace package)
              ws :9877 + http :9878
              ├── session-manager (detect Edge→Chrome→Brave→managed; launch dedicated profile)
              ├── adapter/cri.ts (chrome-remote-interface — only CDP-aware file)
              ├── tabs / observation (a11y tree + DOM → BrowserObservation)
              ├── input (paced agent input + cursor events, owner gate)
              ├── screencast → BrowserViewTransport (JPEG/WS)
              ├── download-manager → Octavius Projects/<P>/Assets/*
              └── paths.ts (~/Octavius Projects root, settings-overridable)
                        │ native master          │ bytes over HTTP :9878
                        ▼                        ▼
          Octavius Projects/<P>/Assets/…   handleFileUpload → importPipeline
                                           (validate→probe→sha256→OPFS cache→MediaAsset)
```

### BrowserControlAdapter (V1 contract — `browser-agent-runtime/src/adapter/`)

```ts
interface BrowserControlAdapter {
  launch(opts: { profileDir: string; executablePath?: string }): Promise<void>;
  close(): Promise<void>;
  navigate(url: string): Promise<void>;
  back(): Promise<void>; forward(): Promise<void>; reload(): Promise<void>;
  newTab(url?: string): Promise<Tab>; switchTab(id: string): Promise<void>; closeTab(id: string): Promise<void>;
  click(target: TargetRef): Promise<void>;
  type(target: TargetRef, text: string): Promise<void>;
  keypress(key: string): Promise<void>;
  scroll(deltaY: number): Promise<void>;
  observe(): Promise<BrowserObservation>;
  startScreencast(cb: (jpegBase64: string, meta: ScreencastMeta) => void): Promise<void>;
  stopScreencast(): Promise<void>;
  on(event: BrowserRuntimeEvent, cb: Function): void;
}
```

Only `adapter/cri.ts` imports `chrome-remote-interface`.

---

## 3. Reuse Map (what comes from where)

| New element | Existing element reused | Source |
|---|---|---|
| Tool registration | `buildEditorTools()` + SYSTEM_PROMPT | `video-editor/src/features/editor/ai/tools/registry.ts:128, :19` |
| Download approval | `needsApproval` + `capability-map` entry | `ai/tools/approval-policy.ts:17`, `ai/capability-map.ts` |
| Approval UI | `ToolApprovalCard` | `ai/ui/tool-approval-card.tsx:25` |
| "Agent waits for user" pattern | file-picker bridge | `ai/file-picker-bridge.ts` |
| Media registration | `handleFileUpload → importPipeline.importFile` | `src/store/upload-store.ts:627`, `media/pipeline/import-pipeline.ts:172` |
| OPFS cache | `OpfsMediaStore` | `media/storage/opfs-media-store.ts:11` |
| Runtime detect + hello | native runtime pattern + `protocol.ts` | `hooks/use-native-runtime.ts:55`, `render/shared/protocol.ts`, `api/caption-backend/route.ts:21` |
| Filename sanitization | `sanitizeFilename` | `connector/src/package/media-naming.ts:4` |
| Event bus pattern | `ImportEventBus` | `media/events.ts:138` |
| Floating window | `FloatingControl`/`CropModal` + `react-draggable` | `editor.tsx:~L966`, `package.json` |
| Media record | `MediaAsset` extended with `native` ref | `engine/engine-core.ts:104` |

---

## 4. Agent Tools (D4 — registered on existing ToolLoopAgent)

`browser_navigate`, `browser_back`, `browser_forward`, `browser_reload`, `browser_click`, `browser_type`, `browser_keypress`, `browser_scroll`, `browser_wait`, `browser_get_page_state`, `browser_get_tabs`, `browser_switch_tab`, `browser_open_tab`, `browser_close_tab`, `browser_find`, `browser_wait_for_user`, `browser_download` (**needsApproval**), `browser_stop`

Each returns compact `BrowserObservation` so the 12-step loop is the PRD §18 OBSERVE→DECIDE→ACT loop. `TargetRef` resolution: `semantic → a11y → DOM → text+geometry → coords` (stale ⇒ re-observe).

---

## 5. Takeover & Auth Flow (user-clarified — validated by example §§11–12)

```
Agent controlling → wall (login/CAPTCHA) → browser_wait_for_user
  ⇒ owner='user', agentState='authentication_required', session/tabs/cookies preserved
  ⇒ popup banner "Sign in here — the agent is paused" + AI Editor message
  ⇒ user's cursor/keyboard → real Chromium via streamed viewport (Input.*)
  ⇒ user clicks Resume (or says "done") → owner='agent' → next tool RE-observes URL/DOM/tabs before acting
```

---

## 6. Download → Native Master → Media Bin (D3 — validated by example §§13–16)

```
User "Download that" → browser_download (ToolApprovalCard) → runtime clicks real site download
  → integrity (size>0, MIME/magic) → Octavius Projects/<Project>/Assets/<Type>/city-traffic-night-a82f.mp4
  → runtime returns {nativePath, sha256, size, mime}
  → web app HTTP GET :9878 → probe (mediainfo.js) → MediaAsset with native ref (master) + OPFS cache
  → provenance {sourceUrl, license, author, checksum} on record
  → media bin refreshes (existing events)
```

**Persistence extension:** `media/storage/asset-ref.ts` gains `native:` kind; `editor.tsx:210 loadProjectFromStorage` resolves native refs: verify via runtime → OPFS cache fallback → else "missing, reconnect" state. Solves Day-5 reopen (§16).

---

## 7. Example Walkthrough Validation

The plan was verified against the concrete example "Find me a cinematic city traffic B-roll clip" (§§1–17 in user message):

| Step | Example action | Plan coverage |
|---|---|---|
| 1. User in AI Editor | `ToolLoopAgent` receives instruction | D4 — same agent, browser tools registered |
| 2. Runtime launch | Edge→Chrome→Brave→managed, dedicated profile | D1+D5, session-manager |
| 3. Popup appears | `BrowserAgentWindow` beside editor, activity overlay outside page | §1.3, D2 |
| 4. JPEG stream | CDP screencast → WS :9877 → LiveBrowserViewport (visual only) | D2, BrowserViewTransport |
| 5. Search | `browser_search` → CDP type/submit, activity ✓ | Tools, pacing 20–60ms/char |
| 6. Semantic observation | a11y tree + DOM → BrowserObservation (Videos/Images buttons, links) | observation.ts |
| 7. Interrupt "Go to Videos" | same sessionId, `browser_click` on Videos target | session + TargetRef |
| 8. Cursor | `CursorOverlay` 150–450ms travel, 100–300ms pause | input.ts |
| 9. Scroll slowly | `browser_scroll` 300–700px increments, interruptible | input.ts |
| 10. "Open third one" | re-observe → resolve third candidate from current observation | mandatory re-observe |
| 11. Auth wall | `browser_wait_for_user`, owner=user, user signs in inside popup | §5 above |
| 12. Resume | re-observe URL/DOM/tabs before next action | §5 |
| 13. Download | `browser_download` + ToolApprovalCard | D4, needsApproval |
| 14. Native location | `Octavius Projects/<P>/Assets/Video/...` | D3, paths.ts |
| 15. Import pipeline | native master → probe → SHA-256 → OPFS cache → MediaAsset → media bin | §6 |
| 16. Day-5 reopen | native ref verified, else cache/missing state | asset-ref extension |
| 17. Separation | Agent=brain, Runtime=hands, Chromium=env, JPEG=eyes; native=master, OPFS=cache | architecture |

**Result: coherent** — no second agent, no profile contamination, no re-download, no fake browser.

---

## 8. Events (PRD §24 — one new bus `browserEventBus`)

`session.created/ready/closed · navigation.started/completed/failed · tab.created/switched/closed · action.started/completed/failed · cursor.move/click · input.type · scroll · user.takeover/released · agent.paused/resumed · authentication.required · access_blocked · asset.discovered/selected · download.requested/started/progress/completed/failed · asset.import.completed/failed`

---

## 9. Phased Implementation

### Phase 0 — Runtime PoC (prove live-browser quality FIRST — per user note)

- `browser-agent-runtime/` skeleton: `adapter/cri.ts` over `chrome-remote-interface`, `session-manager` (detect+dedicated profile), WS `:9877` hello handshake (mirrors `protocol.ts`), `screencast.ts` (startScreencast → JPEG), `input.ts` (cursor events).
- Throwaway HTML viewer rendering frames + `CursorOverlay`.
- **Exit:** Open real Chromium → show in popup → visibly type into Google → move/click → scroll → pause → manually interact → resume → agent continues from new state. **If this fails, fix transport before proceeding.**

### Phase 1 — Popup Window

- `BrowserAgentWindow` + `TabStrip` + `NavigationBar`/`AddressBar` + maximize/minimize/drag (react-draggable), stores, `browserRuntimeClient` detect/handshake, popup-open choreography (<500ms shell), close ⇒ pause+notice.
- Tools `navigate/back/reload/newTab/switchTab/closeTab/observe` registered in `registry.ts`.
- **Exit:** PRD §82 criteria 1–8.

### Phase 2 — Human Intervention & Auth

- Ownership machine (`owner` gate in runtime), Pause/Stop/Resume, user input routing, cursor/typing pacing, `browser_wait_for_user` + banner, shortcuts, a11y.
- **Exit:** Full §39 state machine demoed.

### Phase 3 — Asset Discovery

- `observation.ts` → `AssetCandidate` + license states, `browser_find/click/type/scroll`, `AssetCandidateCard` + `LicenseStatus` in AI editor, §53 activity language.
- **Exit:** "find B-roll" produces candidate cards with provenance, mid-search redirects work.

### Phase 4 — Download/Import

- `download-manager` → native folder, `browser_download` approval-gated, HTTP `:9878` → probe → `native` ref + OPFS cache + provenance, dedup/SHA-256, progress, cleanup.
- **Exit:** §83 acquisition criteria; asset survives restart.

### Phase 5 — Hardening

- Recovery matrix, log hygiene (no secrets), session/temp cleanup, perf, test matrix via existing `node --test` (`video-editor/tests/` pattern) for sanitization, protocol, dedup, extractors, ownership gate.

---

## 10. Risks

- **Screencast latency** — measured in Phase 0; swap behind `BrowserViewTransport` if needed.
- **Anti-bot** — never bypassed; pause to user; source registry biased to tolerant free-stock sites.
- **Prompt injection** — structured tool args + approval gates + SYSTEM_PROMPT boundary (page text = data).
- **pnpm discipline** — no `npm install` in `video-editor/` (README warning).

---

## 11. Next Step

Phase 0 is the gate. Do not build Phases 1–5 until:

> Open real Chromium → show it in Octavius popup → visibly type → move/click → scroll → pause → manually interact → resume → agent continues from new state

passes on Windows with `chrome-remote-interface` + dedicated profile + JPEG/WS.

