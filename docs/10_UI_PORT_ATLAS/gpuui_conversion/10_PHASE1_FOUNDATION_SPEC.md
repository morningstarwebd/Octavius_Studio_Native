# 10. Phase 1 foundation — concrete specification

Status before implementation: **Not implemented**. This is the file-level plan
that Phase 1 implements, then verifies with real compiler/test output.

## 10.1 Files to create

```
apps/native-gpui/
  Cargo.toml              standalone workspace; gpui = "=0.2.2" (pinned, exact)
  src/main.rs             Application::new().run(...), 1600x900 window
  src/design_tokens.rs    typed token functions from globals.css (single owner)
  src/geometry.rs         pure geometry constants + split math + unit tests
  src/shell.rs            AppShell + Navbar + four workspace placeholder panes
```

No engine crate is modified. No React/Tauri file is modified.

## 10.2 Verified API used (docs.rs gpui 0.2.2)

- `Application::new()`, `Application::run<F: FnOnce(&mut App)>` — `struct.Application.html`
- `App::open_window<V: Render>(WindowOptions, FnOnce(&mut Window, &mut App) -> Entity<V>)`
  — `struct.App.html`
- `WindowOptions: Default` with `window_bounds`, `titlebar`, ... — `struct.WindowOptions.html`
- `WindowBounds::Windowed(Bounds<Pixels>)`; `Bounds::new(Point, Size)`
  — `enum.WindowBounds.html`, `struct.Bounds.html`
- `TitlebarOptions { title: Option<SharedString>, ..Default::default() }`
  — `struct.TitlebarOptions.html`
- `Render::render(&mut self, &mut Window, &mut Context<Self>) -> impl IntoElement`
  — `trait.Render.html`
- `div()`, `size_full()`, `flex()`, `flex_col()`, `bg()`, `text_color()`,
  `text_size()`, `px()`, `border_1()` — `trait.Styled.html`, `fn.div.html`
- `cx.new(...)`, `Context::notify()`, `Context::listener(...)`,
  `ParentElement::child(...)` — `trait.AppContext.html`, `struct.Context.html`
- `pub fn rgb(hex: u32) -> Rgba` — `fn.rgb.html` (**note: returns `Rgba`, not
  `Hsla`**). Tokens therefore store `Rgba`.

## 10.3 Design-token scope (exact values from globals.css)

Functions: `background` `#101014`, `foreground` `#E6E6EC`, `card` `#17171C`,
`popover` `#202027`, `secondary` `#1E1E26`, `muted` `#1B1B21`,
`border` `#34343E`, `input` `#202027`, `primary` `#A78BFA`,
`destructive` `#ff6b61`, `accent_deep` `#7C5CFF`, `playhead` `#EF4444`.
Geometry: navbar 48, timeline ruler 28, track label 140, handle 8,
outer split 25/55/20, left 59/41, center 60/40, top 70/30.

## 10.4 Acceptance criteria

1. `cargo check --manifest-path apps/native-gpui/Cargo.toml` exits 0.
2. `cargo test --manifest-path apps/native-gpui/Cargo.toml` passes with reported
   counts (geometry + token invariants).
3. The window opens at 1600×900 with title `Octavius Studio Native (GPUI)` and
   the dark `#101014` shell; captured with `verify/capture-native.ps1` if a
   display is available in this session.
4. Every new file is ≤ 320 lines.
5. Report state: Implemented (compile-checked) / Unit-tested (if tests run) —
   **not** "visually verified" until the screenshot is captured and compared.

## 10.5 Explicit non-goals for Phase 1

No engine bridge, no video surface, no timeline content, no real project data,
no removal of Tauri/React, no claims of visual parity beyond background and
shell geometry.
