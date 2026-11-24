# 8. Testing and visual regression strategy

## 8.1 Golden reference

- **[V]** Golden React screenshot: `verify/n1-react-golden.png`, 1600×900,
  empty edit workspace, dark theme, source/project left, preview/center,
  effect-controls right, empty V1/A1 timeline, red playhead at 0,
  timecode `00:00:00:00`.
- **[V]** Geometry record: `verify/N1_SHELL.md` — center x=404 w=871, right
  x=1283 w=317, timeline y=566 h=334 (logical px at scale 1.0).
- **[V]** Other captures: `n1-shell-native.png`, `n1-full-phys.png`,
  `n1-resized-1400x700.png`, `n2-icons-1600x900.png`; harnesses
  `verify/capture-native.ps1`, `verify/gui-ab/capture.ps1`.
- **[D]** Use the **live** CSS tokens from `globals.css` as the numeric oracle;
  `N1_SHELL.md`'s older colour values are historical and must not be copied.

## 8.2 Screenshot capability — verified constraint

**[V]** Published gpui 0.2.2 has no public screenshot/offscreen API. Zed's
`capture_screenshot` is internal, macOS-only and Metal-based. Rune's `--snap`
CLI has **no GPUI equivalent**; do not assume one.

**[P]** Therefore visual regression uses OS-level window capture:
`verify/capture-native.ps1` (Win32 `EnumWindows` + `CopyFromScreen`) with fixed
`-Width 1600 -Height 900`, a settle delay, and a fresh process per run. Capture
the GPUI window by its verified `TitlebarOptions.title`. Compare against the
React golden with a deterministic image diff (threshold per region; report
RGB delta statistics, not a subjective "looks close").

## 8.3 Test ladder

| Level | GPUI-side tests | Evidence required |
|---|---|---|
| Unit | token conversions, time math, fit/fill/native geometry, slice matching, drag threshold | `cargo test -p octavius-gpui` (exact counts recorded) |
| Contract | bridge command encoding, revision/change handling, fail-closed surface state | targeted test binaries |
| Integration | shell + workspace + bridge with a real `Store`; project dispatch round-trip | fresh-process test |
| E2E | open project → edit → save → reopen; workspace switching; playback scrubbing | captured window + logs |
| Visual | per-panel golden parity at defined states | diff statistics + screenshots |
| Audit | independent session inspects source and production call paths | verification matrix |

## 8.4 Behavioural regression checks (must survive the port)

- Playhead: 3px drag threshold, throttled seek, synchronous release commit.
- Drag session: local-only during drag, one native batch on release, Escape
  restores snapshot.
- Effect controls: `kfEpsilon`, auto-keyframe, `beginEffectDrag/tick/endEffectDrag`;
  `PropertyRow` not flattened into a generic field row.
- Undo/redo shortcuts and dispatch semantics (`dispatch(UNDO)` is a no-op in
  the current model; undo goes through the store API).
- Panel visibility defaults: scopes/rotoscope/aiChat false, others true.
- Reduced-motion instant fallback for panel animation.
- Overlay dismissal: Escape closes topmost surface and restores focus.

## 8.5 Existing commands to keep using

```
cargo test -p octavius-core -p octavius-app
cargo test -p octavius-tauri-shell --test smoke_startup
node --import tsx --test apps/editor-ui/tests/native-authority-contract.test.ts
CANONICAL_PARITY_TEST=1 cargo test -p integration-tests --test canonical_parity_test -- --test-threads=1
```

**[D]** Do not run the full workspace suite on every edit; tiered verification
(`cargo check` per slice → targeted test → affected crate → full suite at gate)
per repo engineering rules.

## 8.6 Reporting rule

Every phase report states the eight states explicitly:
Implemented · Unit-tested · Contract-tested · Integration-tested ·
E2E-tested · Independently audited · Deferred · Not implemented.
A green compile is reported as "Implemented (compile-checked)", never as
"verified" or "pixel-perfect".
