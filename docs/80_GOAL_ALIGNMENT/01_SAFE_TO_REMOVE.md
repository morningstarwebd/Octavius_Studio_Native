# Bucket 1 — safe to remove or rewrite

All items below are **documentation-only**. None of them can change what an end user sees
or does. All edits were applied to `Readme.md` on 2026-11-26 while preserving the
pre-existing uncommitted edits in that file.

Line numbers are the pre-edit anchors (see the folder README).

---

## 1. Footer tagline — `:2033`

**Before:** "Web today, Tauri-native tomorrow, same project JSON either way."

**Why it conflicts:** the goal is a native app now, not a future native app. The line
advertises a web product that does not exist as a shipping target.

**After:** "Tauri-native today, one authoritative project model underneath."

**Safe:** yes — marketing text only.

---

## 2. Top summary — `:7`

**Before:** "runs browser-first, migrates state authority to Rust crate-by-crate…"

**Why it conflicts:** "browser-first" describes the starting point, not the product.
Combined with the migration wording it implies the shipped app is still a web app
with a native experiment attached.

**After:** "a browser-derived UI and Rust-authoritative project state, rendered
natively through Tauri…"

**Safe:** yes — summary text only.

---

## 3. "The one architectural idea" — `:89`

**Before:** "Web mode writes through `EngineStore` in TypeScript; desktop mode writes
through `Store` in Rust."

**Why it conflicts:** after the code change recorded in `05_CODE_CHANGE_RECORD.md`
there is no selectable web mode. Rust is the only writer inside the shell.

**After:** Rust is the sole writer; the TS store is the screen's optimistic preview and
a read-only subscriber to Rust truth.

**Safe:** yes — concept text only.

---

## 4. Cross-plane data-flow diagram — `:184-201`

**Before:** the diagram began with
`CMD --> D{"Who is authoritative?"}` and
`D -->|web mode| WS["EngineStore.dispatch / TS reducer"]`.

**Why it conflicts:** that branch is never driven in the compiled app. It invites exactly
the confusion that led to this audit — a reader assumes there are two competing writers.

**After:** the command goes to the facade first; the local `EngineStore` write is labelled
an optimistic preview, and the Rust branch is labelled "inside Tauri". The
`project-changed` → read-only hydration path and the transport-mirror note were kept
unchanged because both are load-bearing.

**Safe:** yes — diagram only.

---

## 5. Bridge section — `:939-942`

**Before:** "`native-authority.ts:65` sets `NATIVE_AUTHORITY_DEFAULT =
"native-authority"` but `getAuthorityMode` always returns `"mirror"` off-shell
(`:113-121`)."

**Why it conflicts:** both symbols were deleted from the source. The README was
asserting dead code was live — and this paragraph sat in the "Layer A" section, so a
reader would trust it.

**After:** a single `isNativeAuthority()` function, true whenever Tauri is present;
no selectable mode and no URL/console override.

**Safe:** yes — factual correction only.

---

## 6. Data & Control Flow table — `:1380`

**Before:** a row labelled "**Web**" described
`Component → useEngineDispatch → dispatch-facade → engineStore.dispatch → …`,
"Pub/sub, `MAX_HISTORY = 10`".

**Why it conflicts:** there is no web product, but the path itself **still runs inside
the native app** as the immediate-paint leg. Deleting the row would hide real behavior;
keeping the "Web" label implies a second product.

**After:** relabelled "**Local optimistic leg (inside the native app)**" and corrected
the mechanism note to `skipHistory = true` in the shell, because Rust owns undo.

**Safe:** yes — label and one clause, no behavior described incorrectly.

---

## 7. Part II high-level architecture — `:1828-1831`

**Before:** "the browser owns interactive editing; … `rust/engine` mirrors the TS
reducer and owns VCS/persistence."

**Why it conflicts:** the TS reducer is no longer an authority that Rust mirrors; Rust
owns the project and the reducer is a preview projection.

**After:** React in the webview owns presentation and input; `rust/engine` owns project
state, undo, persistence and VCS.

**Safe:** yes — prose only.

---

## 8. Rust ⇄ TypeScript ownership table — `:1954`

**Before:** "Project state / undo — TypeScript owns `EngineStore`, commands,
`MAX_HISTORY = 10`; Rust owns a TS-exact port."

**Why it conflicts:** directly contradicts single-writer Rust authority. It is the
clearest contradiction in the whole document.

**After:** TypeScript owns an optimistic preview with no history in the shell; Rust
owns `Project`, undo, VCS.

**Safe:** yes — table cell only.

---

## Item deliberately NOT applied here

The README at `:644-647` (and `runtime/src/pipeline.rs:11-14`) notes a stale Rust
comment claiming unsupported transitions "degrade with a warning and continue" while
the real code fails closed. This is a **code comment**, not README text. It is safe to
correct, but it was left untouched because the request was scoped to documentation.
It is recorded here as a one-line follow-up: fix the comment, do not change behavior.
