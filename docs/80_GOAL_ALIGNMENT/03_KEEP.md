# Bucket 3 — keep (features, not clutter)

These items are the ones most likely to be mistaken for "unnecessary web stuff". Each
one either is a user-visible feature or is intentionally unfinished. The goal explicitly
forbids destroying features or UX, so none of them are removal candidates.

---

## 1. Fifteen Next.js API routes — `:947-952`

**What looks suspicious:** 15 server route handlers (`caption-backend`, `media-search`,
`pexels`, `render`, `research/download`, `transcribe`, `uploads/presign`, `voices`, …)
belong to a Next.js server, but the packaged Tauri app loads a static file bundle from
`editor-ui/out` (`tauri.conf.json:8`).

**Why it must stay:** those routes back user actions — captions, media search, uploads,
AI voices, render. Removing them removes those features. The real problem is
architectural: a native app needs a native replacement or an explicitly configured
external service. That is a fix/design item, not a deletion item.

---

## 2. AI caption sidecar — `:1208-1244`

**What looks suspicious:** Python FastAPI backend, a separate Next frontend, a `GROQ_API_KEY`,
and a deliberately skipped step 11.

**Why it must stay:** this is the AI caption feature. The skipped step is documented as
intentional (passing whole text through the LLM destroys chunk-level timing), and the
out-of-order steps 8/9 are a correctness note — not a reason to delete the pipeline.

---

## 3. Browser agent and owned Chromium — `:1247-1308`

**What looks suspicious:** a second browser (Chromium 157) is spawned, reparented into
the app window and driven over CDP. Two contract invariants (#6 and #10) are pending.

**Why it must stay:** it is a marketed, user-visible feature ("a real, visible, owned
Chromium the user can watch and take over"). Pending invariants mean *finish the
contract*, not *remove the feature*.

---

## 4. Agent X — `:1311-1373`

**What looks suspicious:** 187 capabilities, 184 tools, 17 profiles, a webview-side
planner and a Rust vault.

**Why it must stay:** this is the in-app AI assistant. User-facing. Keep.

---

## 5. Connector interchange — `:1176-1204`

**What looks suspicious:** a standalone TypeScript library with XMEML/SRT/manifest
writers; OMF/AAF/EDL are placeholders.

**Why it must stay:** Premiere/Resolve round-trip is a user feature. Placeholders are
unfinished features to finish or keep honestly labelled.

---

## 6. Legacy export WS/HTTP shim — `:1148-1151`

**What looks suspicious:** ports 9876/9877, a 300 s vs 86,400 s timeout mismatch, and an
origin-check helper that is deliberately not enforced.

**Why it must stay:** I checked the callers in the source, not just the README:
`apps/editor-ui/src/features/editor/interchange/runtime-client.ts:41` still returns
`ws://127.0.0.1:9876`, and `hooks/use-native-runtime.ts:44` returns port 9876. The shim
is live. Fix the timeout and origin handling; do not delete it while those callers exist.

---

## 7. No genuine native compare half — `:1469`, `:1727`

**What looks suspicious:** `comparisonView` is declared but read by neither side; the UI
shows an honest "not available" badge.

**Why it must stay:** the badge is honesty, not clutter. Removing it would hide a
limitation from the user. The correct action is to implement the ungraded half.

---

## 8. Placeholder project actions — `:1479`

**What looks suspicious:** Save As / Save a Copy / Save as Template are placeholders.

**Why it must stay:** they are visible UI actions. Deleting them changes the user
experience; finishing them is the goal.

---

## 9. Guarded timeline features — `:1465`

**What looks suspicious:** Slip / Slide / Rolling / Razor / RateStretch sit behind guards.

**Why it must stay:** they are editing features in the shipped UI. Guards are a safety
design, not dead code.

---

## The rule that decided this bucket

> If removing it would make a user lose a button, panel, workflow, or honest warning,
> it is a feature. Features are finished, not deleted.
