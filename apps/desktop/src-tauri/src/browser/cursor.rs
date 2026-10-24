//! Ghost cursor — the agent's pointer moves inside the real Chromium window
//! (§8.1, §5.7, correction 5).
//!
//! ## Why this is Rust and not React
//!
//! The worker runs under `env_clear()` (`runtime.rs:78`) and has no window
//! handles. It also cannot see the screen. So the pointer has to be driven from
//! the native side, next to the window it belongs to. Doing it in the panel
//! would mean a cursor that moves inside the app's own DOM — which is not the
//! browser. §29/§139 is the difference between "a browser is open somewhere"
//! and "I watched a ghost user work".
//!
//! ## The four guards, and the one that is not like the others
//!
//! | Guard | Fails when | Consequence |
//! |---|---|---|
//! | `foreground` | our HWND is not the foreground window | CDP fallback |
//! | `foregroundStable` | foreground changed between guard and dispatch | CDP fallback |
//! | `ownership` | `owner != Agent` | **hard refusal** |
//! | `userInterrupt` | the human moved the mouse mid-animation | CDP fallback |
//!
//! `ownership` is the deliberate exception. If the human owns the tab, *no* input
//! is dispatched by **either** path — falling back to CDP here would defeat the
//! entire point of the guard, because CDP `Input.dispatchMouseEvent` lands in
//! the same tab the human is using. `runtime.rs`'s ownership lockout already
//! refuses these actions; this module is the second, independent check, and
//! `a_human_owned_tab_is_a_hard_refusal_and_never_a_fallback` holds the line.
//!
//! ## The two coordinate traps
//!
//! 1. **DPI.** `DOM.getBoxModel` returns **CSS pixels**; `SendInput` wants
//!    **physical pixels**. They are the same number only at 100% scaling, so on
//!    a 150% display an unconverted click lands about a third of the way off
//!    the target. [`css_to_physical`] is the only place that conversion happens,
//!    and it is tested at 100/150/200% rather than at the implicit 96 that
//!    hides the bug on a developer's monitor.
//! 2. **Absolute coordinates are not pixels.** With `MOUSEEVENTF_ABSOLUTE`,
//!    `dx`/`dy` are a fraction of the **virtual desktop** normalised to
//!    0..=65535. Passing raw screen pixels clamps almost every coordinate to an
//!    extreme and throws the pointer into a corner. [`os::normalize`] does it.

use super::perception::model::Owner;

/// The baseline Windows defines as 100% scaling.
///
/// Not a "typical" DPI: using anything else here would make the real conversion
/// untestable, because every test would be asserting against a guess.
pub const BASE_DPI: u32 = 96;

/// Convert a CSS-pixel coordinate to a physical screen pixel.
///
/// `(css * dpi) / 96`, rounded half away from zero.
///
/// Rounding is `.5` up on magnitude rather than Rust's default `.5` to even,
/// because half a pixel has no correct answer here and *consistent* rounding
/// matters more than which way. An off-by-one that flips with parity would make
/// the same click land differently on two runs, which reads as "the agent is
/// unreliable".
pub fn css_to_physical(css: f64, dpi: u32) -> i32 {
    let scaled = css * f64::from(dpi) / f64::from(BASE_DPI);
    if scaled >= 0.0 {
        (scaled + 0.5).floor() as i32
    } else {
        -((-scaled + 0.5).floor() as i32)
    }
}

/// Convert a CSS-pixel *length* to physical pixels, never negative.
///
/// Separate from [`css_to_physical`] because a length has no sign. Routing a
/// width through the coordinate function's negative branch would turn `-0.0`
/// and a small negative measurement into sign-flipped nonsense, and a negative
/// width handed to `SetWindowPos` is a silent no-op rather than an error.
pub fn css_length_to_physical(css: f64, dpi: u32) -> i32 {
    css_to_physical(css.abs(), dpi)
}

/// Where a DPI reading came from, so a measurement is distinguishable from a
/// guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DpiSource {
    /// `GetDpiForWindow` returned a real per-monitor value.
    Measured(u32),
    /// The API was unavailable or returned 0; 96 was assumed.
    Assumed,
}

impl DpiSource {
    pub fn dpi(self) -> u32 {
        match self {
            DpiSource::Measured(dpi) => dpi,
            DpiSource::Assumed => BASE_DPI,
        }
    }

    /// Whether this reading came from the OS rather than from a default.
    pub fn is_measured(self) -> bool {
        matches!(self, DpiSource::Measured(_))
    }
}

/// Why the OS cursor path was not taken.
///
/// Every variant except [`CursorError::Ownership`] is a *fallback*: the caller
/// should use CDP instead and report `cursor: "cdp-fallback"`. `Ownership` is
/// not, and [`CursorError::is_fallback`] is how that distinction is expressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorError {
    /// Our window is not in the foreground. The human is looking at something
    /// else; yanking their pointer toward a window they are not looking at is
    /// hostile, and Windows would frequently drop the input anyway.
    NotForeground,
    /// The foreground window changed between the guard and the dispatch — a race
    /// with the human alt-tabbing, or with another app stealing focus.
    ForegroundChanged,
    /// The human moved the mouse during our animation. Their intent wins.
    UserInterrupted,
    /// The human owns the tab. **Hard refusal** — see the module header.
    Ownership,
    /// `GetDpiForWindow` gave us nothing, and we will not guess on a display
    /// that may not be at 100%.
    DpiUnavailable,
    /// `SendInput` reported zero events sent.
    DispatchFailed,
}

impl CursorError {
    /// The stable wire code. These strings are asserted by the worker tests, so
    /// they are part of the contract rather than debug output.
    pub fn code(self) -> &'static str {
        match self {
            CursorError::NotForeground => "CURSOR_NOT_FOREGROUND",
            CursorError::ForegroundChanged => "CURSOR_FOREGROUND_CHANGED",
            CursorError::UserInterrupted => "CURSOR_USER_INTERRUPTED",
            CursorError::Ownership => "OWNERSHIP_REFUSED",
            CursorError::DpiUnavailable => "CURSOR_DPI_UNAVAILABLE",
            CursorError::DispatchFailed => "CURSOR_DISPATCH_FAILED",
        }
    }

    /// Whether CDP may be used instead.
    ///
    /// This is the distinction the module turns on. `Ownership` returns `false`:
    /// the fallback path reaches the *same tab*, so "falling back" there would
    /// send input into a tab the human is driving while appearing to have
    /// refused.
    pub fn is_fallback(self) -> bool {
        !matches!(self, CursorError::Ownership)
    }

    /// The reason to report, or `None` for a hard refusal.
    pub fn fallback_reason(self) -> Option<&'static str> {
        self.is_fallback().then_some(self.code())
    }
}

impl std::fmt::Display for CursorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for CursorError {}

/// Everything the four guards need, gathered before any input is dispatched.
///
/// Split out from the `extern "system"` calls so the guard logic is a pure
/// function of its inputs and can be tested exhaustively without a real cursor
/// or a real window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuardInputs {
    /// Who owns the tab. Only `Agent` may dispatch.
    pub owner: Owner,
    /// The Octavius Chromium HWND, as an opaque handle.
    pub browser_hwnd: isize,
    /// `GetForegroundWindow()` sampled at guard time.
    pub foreground_at_guard: isize,
    /// `GetForegroundWindow()` sampled again immediately before dispatch.
    pub foreground_at_dispatch: isize,
    /// Whether the human moved the mouse during our cursor animation.
    pub user_moved_mouse: bool,
}

/// Run the four mandatory guards, in order.
///
/// Order is load-bearing:
///
/// 1. **Ownership first.** A refusal must not depend on window state. Checked
///    last, a `NotForeground` would "fall back" to CDP and dispatch into the
///    human's tab — the exact bug this guard exists to prevent — so the hard
///    refusal has to be reached before any fallback decision is made.
/// 2. **Foreground, then `foregroundStable`.** The first is a state check; the
///    second closes the race between it and the dispatch. Checking stability
///    first would be meaningless, since there is nothing to be stable relative
///    to.
/// 3. **`userInterrupt` last.** It is the only one that can change while we are
///    animating.
pub fn check_guards(inputs: &GuardInputs) -> Result<(), CursorError> {
    if !inputs.owner.may_act() {
        return Err(CursorError::Ownership);
    }
    if inputs.browser_hwnd == 0 {
        // A null handle can never be a legitimate foreground window, so this is
        // refused rather than "succeeding" against nothing.
        return Err(CursorError::NotForeground);
    }
    if inputs.foreground_at_guard != inputs.browser_hwnd {
        return Err(CursorError::NotForeground);
    }
    if inputs.foreground_at_dispatch != inputs.foreground_at_guard {
        return Err(CursorError::ForegroundChanged);
    }
    if inputs.user_moved_mouse {
        return Err(CursorError::UserInterrupted);
    }
    Ok(())
}

/// What a dispatch reports back to the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorOutcome {
    /// The physical screen point the pointer was moved to.
    pub x: i32,
    pub y: i32,
    /// `"os"` or `"cdp-fallback"`, as §8.5 specifies.
    pub cursor: &'static str,
    /// `None` on the OS path; a [`CursorError::code`] otherwise.
    pub cursor_fallback_reason: Option<&'static str>,
}

impl CursorOutcome {
    pub fn os(x: i32, y: i32) -> Self {
        CursorOutcome {
            x,
            y,
            cursor: "os",
            cursor_fallback_reason: None,
        }
    }

    pub fn fallback(reason: CursorError) -> Self {
        CursorOutcome {
            x: 0,
            y: 0,
            cursor: "cdp-fallback",
            cursor_fallback_reason: reason.fallback_reason(),
        }
    }
}

/// Convert a page-relative CSS point to a physical screen point.
///
/// The agent reasons in CSS pixels relative to the page; `SendInput` needs a
/// screen coordinate. Two transforms, in this order: CSS px -> physical px (the
/// DPI trap), then client -> screen.
///
/// `client_origin` is the window's client-area origin **already in physical
/// screen pixels**, because `ClientToScreen` returns physical pixels. Mixing the
/// two would put the error in the wrong place, where it would look like a DPI
/// bug.
pub fn client_to_screen(css_x: f64, css_y: f64, dpi: u32, client_origin: (i32, i32)) -> (i32, i32) {
    (
        client_origin.0 + css_to_physical(css_x, dpi),
        client_origin.1 + css_to_physical(css_y, dpi),
    )
}

#[cfg(windows)]
mod os {
    //! The `extern "system"` surface.
    //!
    //! Deliberately raw and self-contained. `runtime.rs`'s `windows_window`
    //! module already establishes the house convention of opaque `isize`
    //! handles and hand-declared externs, and sharing an `INPUT` layout across
    //! modules would couple two things that change for different reasons.
    #![allow(non_snake_case)]

    use super::{GuardInputs, Owner, DpiSource};

    /// `POINT` from `windef.h`. `repr(C)` because it crosses the FFI boundary
    /// by pointer.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }

    /// `MOUSEINPUT` from `winuser.h`. The trailing `usize` is `ULONG_PTR`, so
    /// this is 8-byte aligned and 32 bytes on x64.
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct MOUSEINPUT {
        pub dx: i32,
        pub dy: i32,
        pub mouse_data: u32,
        pub dw_flags: u32,
        pub time: u32,
        pub dw_extra_info: usize,
    }

    /// `INPUT` from `winuser.h`. `type` is a union tag; only `INPUT_MOUSE` is
    /// ever built here, and the union takes the size of its largest member,
    /// which is why `MOUSEINPUT` is inlined rather than boxed.
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct INPUT {
        pub r#type: u32,
        pub u: MOUSEINPUT,
    }

    const INPUT_MOUSE: u32 = 0;
    const MOUSEEVENTF_MOVE: u32 = 0x0001;
    const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
    const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
    const MOUSEEVENTF_ABSOLUTE: u32 = 0x8000;

    const SM_XVIRTUALSCREEN: i32 = 76;
    const SM_YVIRTUALSCREEN: i32 = 77;
    const SM_CXVIRTUALSCREEN: i32 = 78;
    const SM_CYVIRTUALSCREEN: i32 = 79;

    extern "system" {
        pub fn SendInput(count: u32, inputs: *mut std::ffi::c_void, size_of_input: u32) -> u32;
        pub fn GetCursorPos(point: *mut POINT) -> i32;
        pub fn SetCursorPos(x: i32, y: i32) -> i32;
        pub fn GetForegroundWindow() -> isize;
        pub fn GetDpiForWindow(window: isize) -> u32;
        pub fn ClientToScreen(window: isize, point: *mut POINT) -> i32;
        pub fn GetSystemMetrics(index: i32) -> i32;
        pub fn Sleep(milliseconds: u32);
    }

    /// The virtual desktop: what absolute mouse coordinates are measured
    /// against.
    ///
    /// Falls back to a 1920x1080 primary screen if the metrics calls fail,
    /// because a zero extent would make every normalisation a division by zero.
    pub(super) fn virtual_screen() -> (i32, i32, i32, i32) {
        // SAFETY: `GetSystemMetrics` takes an int index and has no memory
        // effects; all four indices are constants.
        unsafe {
            let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if width > 0 && height > 0 {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    width,
                    height,
                )
            } else {
                (0, 0, 1920, 1080)
            }
        }
    }

    /// Normalise a physical screen pixel to the 0..=65535 range
    /// `MOUSEEVENTF_ABSOLUTE` expects.
    ///
    /// The second coordinate trap, and the one that looks correct on a
    /// single-monitor machine: the API takes a fraction of the virtual desktop,
    /// not screen pixels.
    pub fn normalize(x: i32, y: i32) -> (i32, i32) {
        let (origin_x, origin_y, width, height) = virtual_screen();
        let nx = i64::from(x - origin_x) * 65_535 / i64::from(width - 1).max(1);
        let ny = i64::from(y - origin_y) * 65_535 / i64::from(height - 1).max(1);
        (
            nx.clamp(0, 65_535) as i32,
            ny.clamp(0, 65_535) as i32,
        )
    }

    /// Read the DPI of the window we are about to drive.
    ///
    /// `GetDpiForWindow` returns 0 on failure *and* on some pre-8.1 systems,
    /// and the two are indistinguishable from here. Both become
    /// [`DpiSource::Assumed`] rather than a silent 96, so a caller can see that
    /// the conversion was a guess.
    pub fn dpi_for_window(window: isize) -> DpiSource {
        // SAFETY: `GetDpiForWindow` takes an opaque HWND and has no
        // preconditions beyond it being a window handle; a null handle returns
        // 0, handled as "unavailable" below.
        let dpi = unsafe { GetDpiForWindow(window) };
        if dpi == 0 {
            DpiSource::Assumed
        } else {
            DpiSource::Measured(dpi)
        }
    }

    /// Sample the guards' inputs for a given window.
    ///
    /// `browser_hwnd` is passed in rather than discovered here: the caller
    /// already knows which window belongs to this session, and re-enumerating
    /// would risk finding a *different* Chromium — the user may well have their
    /// own browser open, which is the entire shared-session premise.
    pub fn sample(browser_hwnd: isize, owner: Owner, user_moved_mouse: bool) -> GuardInputs {
        // SAFETY: `GetForegroundWindow` has no arguments; a 0 handle means
        // "nothing is foreground", which fails the guard rather than matching.
        let foreground = unsafe { GetForegroundWindow() };
        GuardInputs {
            owner,
            browser_hwnd,
            foreground_at_guard: foreground,
            // Re-read by `refresh_foreground` immediately before dispatch.
            foreground_at_dispatch: foreground,
            user_moved_mouse,
        }
    }

    /// Re-sample the foreground window just before dispatching.
    pub fn refresh_foreground(inputs: &mut GuardInputs) {
        // SAFETY: as above.
        inputs.foreground_at_dispatch = unsafe { GetForegroundWindow() };
    }

    pub fn current_cursor_pos() -> (i32, i32) {
        let mut point = POINT::default();
        // SAFETY: `point` is a live, correctly sized POINT. A failure leaves it
        // zeroed, which is a position the human did not choose; the movement
        // check then reads any real position as an interrupt, which is the safe
        // direction to be wrong in.
        unsafe {
            GetCursorPos(&mut point);
        }
        (point.x, point.y)
    }

    /// Has the human moved the mouse away from `start`?
    pub fn mouse_moved_since(start: (i32, i32)) -> bool {
        current_cursor_pos() != start
    }

    pub fn set_cursor_pos(x: i32, y: i32) -> bool {
        // SAFETY: two integers, no memory effects.
        unsafe { SetCursorPos(x, y) != 0 }
    }

    pub fn sleep(ms: u32) {
        // SAFETY: cannot fail.
        unsafe {
            Sleep(ms);
        }
    }

    /// The window's client-area origin in physical screen pixels.
    pub fn client_origin(window: isize) -> (i32, i32) {
        let mut point = POINT::default();
        // SAFETY: `point` is a live POINT. A failure leaves it at the origin,
        // which puts a click at the window's own top-left rather than somewhere
        // arbitrary.
        unsafe {
            ClientToScreen(window, &mut point);
        }
        (point.x, point.y)
    }

    fn send(flags: u32, x: i32, y: i32) -> u32 {
        let (nx, ny) = if flags & MOUSEEVENTF_ABSOLUTE != 0 {
            normalize(x, y)
        } else {
            (x, y)
        };
        let mut input = INPUT {
            r#type: INPUT_MOUSE,
            u: MOUSEINPUT {
                dx: nx,
                dy: ny,
                mouse_data: 0,
                dw_flags: flags,
                time: 0,
                // Agent marker: injected input is re-broadcast system-wide and
                // would otherwise be read back by the takeover hooks as human
                // input. See native_input::AGENT_EXTRA_INFO.
                dw_extra_info: crate::browser::native_input::AGENT_EXTRA_INFO,
            },
        };
        // SAFETY: `input` is a live, correctly sized INPUT and `count` is 1, so
        // the callee reads exactly the memory we initialised. `cbSize` must
        // equal the struct size — a mismatch makes `SendInput` report zero
        // events sent — which is why it is computed rather than hardcoded.
        unsafe { SendInput(1, (&mut input as *mut INPUT).cast(), std::mem::size_of::<INPUT>() as u32) }
    }

    /// Dispatch one absolute mouse move to a physical screen point.
    ///
    /// Returns the number of events Windows accepted. `0` means the input was
    /// blocked — most often by UIPI, when our process is not foreground — which
    /// is the same situation `NotForeground` describes, so the caller reports a
    /// fallback rather than a crash.
    pub fn dispatch_move(x: i32, y: i32) -> u32 {
        send(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, x, y)
    }

    /// Dispatch a left button press or release at a physical screen point.
    pub fn dispatch_button(x: i32, y: i32, down: bool) -> u32 {
        let flag = if down {
            MOUSEEVENTF_LEFTDOWN
        } else {
            MOUSEEVENTF_LEFTUP
        };
        send(flag | MOUSEEVENTF_ABSOLUTE, x, y)
    }
}

#[cfg(windows)]
pub use os::{client_origin, current_cursor_pos, dpi_for_window, mouse_moved_since, set_cursor_pos};

/// Move the pointer to a physical screen point, in `steps` increments.
///
/// The animation is not decoration. A cursor that teleports reads as a
/// synthetic event; one that travels reads as a hand. It is also the window in
/// which `userInterrupt` is detectable — a human who grabs the mouse mid-flight
/// stops us, which is the entire point of animating rather than jumping.
///
/// Returns `Ok(())` on the OS path. Every other outcome is a [`CursorError`];
/// the caller decides between a CDP fallback and a hard refusal with
/// [`CursorError::is_fallback`].
#[cfg(windows)]
pub fn move_cursor_to(
    browser_hwnd: isize,
    owner: Owner,
    x: i32,
    y: i32,
    steps: u16,
    step_delay_ms: u8,
) -> Result<(), CursorError> {
    // `steps == 0` would divide by zero below. One step is the honest reading
    // of "no animation requested": still a move, just not an animated one.
    let steps = steps.max(1);
    let start = os::current_cursor_pos();
    let mut inputs = os::sample(browser_hwnd, owner, false);
    check_guards(&inputs)?;

    for step in 1..=steps {
        // Both re-checks run on *every* step, not once at the top: a human who
        // grabs the mouse halfway through a 20-step move must stop it halfway,
        // not at the end.
        if os::mouse_moved_since(start) {
            return Err(CursorError::UserInterrupted);
        }
        os::refresh_foreground(&mut inputs);
        check_guards(&inputs)?;

        let t = f64::from(step) / f64::from(steps);
        let next_x = start.0 + ((x - start.0) as f64 * t).round() as i32;
        let next_y = start.1 + ((y - start.1) as f64 * t).round() as i32;
        if os::dispatch_move(next_x, next_y) == 0 {
            return Err(CursorError::DispatchFailed);
        }
        if step < steps && step_delay_ms > 0 {
            os::sleep(u32::from(step_delay_ms));
        }
    }
    Ok(())
}

/// Click at a physical screen point.
///
/// No animation: a click is instantaneous, and animating it would widen the
/// window in which a human's stray movement could be read as consent. The
/// cursor is placed first so the click lands where the user just watched it go.
#[cfg(windows)]
pub fn click_at(browser_hwnd: isize, owner: Owner, x: i32, y: i32) -> Result<(), CursorError> {
    let mut inputs = os::sample(browser_hwnd, owner, false);
    os::refresh_foreground(&mut inputs);
    check_guards(&inputs)?;

    if !os::set_cursor_pos(x, y) {
        return Err(CursorError::DispatchFailed);
    }
    if os::dispatch_button(x, y, true) == 0 || os::dispatch_button(x, y, false) == 0 {
        return Err(CursorError::DispatchFailed);
    }
    Ok(())
}

/// What an action reports back about its pointer, per §8.5.
///
/// Serialised into `BrowserCommandResult` so the agent - and the panel - can
/// tell "I moved a real cursor and you watched it" from "a guard failed and the
/// event went through CDP". The two are not equivalent: the CDP path delivers
/// the event to the page but shows the user nothing, and an agent that cannot
/// see the difference will describe a fallback as a visible interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorReport {
    /// `"os"` or `"cdp-fallback"`.
    pub cursor: &'static str,
    /// `None` on the OS path and on a hard refusal. A refusal is not a
    /// fallback; reporting a reason here would tell the caller to try the other
    /// path, which for `OWNERSHIP_REFUSED` means dispatching into the human's
    /// tab.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor_fallback_reason: Option<&'static str>,
    /// The absolute physical screen point used, after scaling and the
    /// client-area offset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen_point: Option<ScreenPoint>,
    /// The DPI the conversion used, and whether it was measured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dpi: Option<DpiReport>,
}

impl CursorReport {
    /// A fallback with no attributable reason.
    ///
    /// Used when there was never a reason to attribute: no window to point at, or
    /// no OS cursor path on this platform. Distinct from
    /// [`CursorReport::fallback`] precisely because a missing explanation must not
    /// be dressed up as a diagnostic — an agent that sees a code will go looking
    /// for the fault it names, and there isn't one.
    pub const fn fallback_unattributed() -> Self {
        CursorReport {
            cursor: "cdp-fallback",
            cursor_fallback_reason: None,
            screen_point: None,
            dpi: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ScreenPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DpiReport {
    pub value: u32,
    /// `false` means the value is [`BASE_DPI`] assumed, not read. Surfaced so a
    /// caller can refuse to act rather than click at the wrong place.
    pub measured: bool,
}

impl CursorReport {
    /// The OS path: a real cursor moved, at a known screen point.
    pub fn os(point: (i32, i32), dpi: DpiSource) -> Self {
        CursorReport {
            cursor: "os",
            cursor_fallback_reason: None,
            screen_point: Some(ScreenPoint {
                x: point.0,
                y: point.1,
            }),
            dpi: Some(DpiReport {
                value: dpi.dpi(),
                measured: dpi.is_measured(),
            }),
        }
    }

    /// A fallback, with the guard that forced it.
    ///
    /// Also the shape a hard refusal takes if a caller needs to report one:
    /// [`CursorError::Ownership::fallback_reason`] is `None`, so the refusal
    /// carries neither a reason nor a screen point and cannot be mistaken for
    /// "try the other path". A refusal normally does not reach here at all —
    /// the command returns an error — but the type makes misuse harmless rather
    /// than merely discouraged.
    pub fn fallback(reason: CursorError) -> Self {
        CursorReport {
            cursor: "cdp-fallback",
            cursor_fallback_reason: reason.fallback_reason(),
            screen_point: None,
            dpi: None,
        }
    }

    /// Whether a real cursor moved.
    pub fn used_os_cursor(&self) -> bool {
        self.cursor == "os"
    }
}

/// Build the report for an action whose pointer the OS already drove.
///
/// `css_point` is what the agent asked for, in CSS pixels relative to the
/// viewport; `client_origin` is the window's client area in physical screen
/// pixels. Both halves of the conversion happen here so no caller can forget
/// one - a caller that scaled but forgot the offset would click in the right
/// place on the wrong monitor.
pub fn report_for_point(
    css_point: (f64, f64),
    client_origin: (i32, i32),
    dpi: DpiSource,
) -> CursorReport {
    CursorReport::os(
        client_to_screen(css_point.0, css_point.1, dpi.dpi(), client_origin),
        dpi,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The happy path: the agent owns the tab, our window is foreground and
    /// stayed foreground, and the human did not touch the mouse.
    fn agent_owns_foreground() -> GuardInputs {
        GuardInputs {
            owner: Owner::Agent,
            browser_hwnd: 100,
            foreground_at_guard: 100,
            foreground_at_dispatch: 100,
            user_moved_mouse: false,
        }
    }

    #[test]
    fn the_happy_path_passes_every_guard() {
        assert_eq!(check_guards(&agent_owns_foreground()), Ok(()));
    }

    #[test]
    fn it_falls_back_when_our_window_is_not_foreground() {
        let mut inputs = agent_owns_foreground();
        inputs.foreground_at_guard = 999;
        let error = check_guards(&inputs).unwrap_err();
        assert_eq!(error, CursorError::NotForeground);
        assert!(
            error.is_fallback(),
            "a background window is a fallback, not a refusal"
        );
        assert_eq!(error.fallback_reason(), Some("CURSOR_NOT_FOREGROUND"));
    }

    #[test]
    fn it_falls_back_when_the_foreground_changed_underneath_us() {
        // The guard passed, then the human alt-tabbed before we dispatched.
        let mut inputs = agent_owns_foreground();
        inputs.foreground_at_dispatch = 999;
        let error = check_guards(&inputs).unwrap_err();
        assert_eq!(error, CursorError::ForegroundChanged);
        assert!(error.is_fallback());
    }

    #[test]
    fn a_human_owned_tab_is_a_hard_refusal_and_never_a_fallback() {
        // This is the one that matters. If `Ownership` were a fallback, the CDP
        // path would dispatch into the same tab the human is driving — input
        // the user explicitly took away, sent by the code that refused.
        for owner in [Owner::User, Owner::Paused] {
            let mut inputs = agent_owns_foreground();
            inputs.owner = owner;
            let error = check_guards(&inputs).unwrap_err();
            assert_eq!(error, CursorError::Ownership, "{owner:?} must be a refusal");
            assert!(
                !error.is_fallback(),
                "{owner:?} must not offer a CDP fallback: the fallback reaches the \
                 same tab the human is using"
            );
            assert_eq!(error.fallback_reason(), None);
            assert_eq!(error.code(), "OWNERSHIP_REFUSED");
        }
    }

    #[test]
    fn ownership_is_checked_before_any_fallback_decision() {
        // Ordering guard. With a non-agent owner *and* a background window the
        // result must still be the hard refusal. Checked last, `NotForeground`
        // would win and the caller would fall back to CDP — dispatching into a
        // tab the human owns.
        let inputs = GuardInputs {
            owner: Owner::User,
            browser_hwnd: 100,
            foreground_at_guard: 999,
            foreground_at_dispatch: 999,
            user_moved_mouse: true,
        };
        assert_eq!(check_guards(&inputs), Err(CursorError::Ownership));
    }

    #[test]
    fn it_aborts_when_the_human_moves_the_mouse() {
        let mut inputs = agent_owns_foreground();
        inputs.user_moved_mouse = true;
        let error = check_guards(&inputs).unwrap_err();
        assert_eq!(error, CursorError::UserInterrupted);
        assert!(error.is_fallback());
    }

    #[test]
    fn a_null_window_handle_is_never_foreground() {
        // `GetForegroundWindow` returns 0 when nothing is foreground, such as
        // on a locked workstation. A null browser handle must fail the guard
        // rather than accidentally matching it.
        let inputs = GuardInputs {
            owner: Owner::Agent,
            browser_hwnd: 0,
            foreground_at_guard: 0,
            foreground_at_dispatch: 0,
            user_moved_mouse: false,
        };
        assert_eq!(check_guards(&inputs), Err(CursorError::NotForeground));
    }

    #[test]
    fn the_guard_codes_are_distinct() {
        let codes = [
            CursorError::NotForeground.code(),
            CursorError::ForegroundChanged.code(),
            CursorError::UserInterrupted.code(),
            CursorError::Ownership.code(),
            CursorError::DpiUnavailable.code(),
            CursorError::DispatchFailed.code(),
        ];
        let mut unique = codes.to_vec();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), codes.len(), "two guards share a code");
    }

    #[test]
    fn exactly_one_error_is_a_refusal() {
        // Not "at least one" and not "the ownership one": exactly one. A second
        // refusal would mean a second path that skips the fallback decision, and
        // a test that only checked `Ownership` would not notice.
        let refusals = [
            CursorError::NotForeground,
            CursorError::ForegroundChanged,
            CursorError::UserInterrupted,
            CursorError::Ownership,
            CursorError::DpiUnavailable,
            CursorError::DispatchFailed,
        ]
        .into_iter()
        .filter(|e| !e.is_fallback())
        .count();
        assert_eq!(refusals, 1, "the set of hard refusals changed");
    }

    // ── the DPI conversion, at scales other than the developer's monitor ──

    #[test]
    fn css_pixels_are_physical_pixels_at_100_percent() {
        assert_eq!(css_to_physical(0.0, 96), 0);
        assert_eq!(css_to_physical(100.0, 96), 100);
        assert_eq!(css_to_physical(1234.0, 96), 1234);
    }

    #[test]
    fn css_pixels_scale_by_one_and_a_half_at_150_percent() {
        // The bug this exists for: 100 CSS px is 150 physical px here, so an
        // unconverted click lands 50px short.
        assert_eq!(css_to_physical(100.0, 144), 150);
        assert_eq!(css_to_physical(10.0, 144), 15);
        assert_eq!(css_to_physical(1.0, 144), 2); // 1.5 rounds up
    }

    #[test]
    fn css_pixels_double_at_200_percent() {
        assert_eq!(css_to_physical(100.0, 192), 200);
        assert_eq!(css_to_physical(0.5, 192), 1);
    }

    #[test]
    fn the_conversion_is_monotonic_and_sign_preserving() {
        let mut previous = i32::MIN;
        for step in -500i32..=500 {
            let css = f64::from(step) / 10.0;
            let value = css_to_physical(css, 144);
            assert!(value >= previous, "conversion is not monotonic at {step}");
            // Sign preservation only holds once the value rounds to at least
            // one whole pixel. `css_to_physical(-0.3, 144)` is -0.45 physical
            // px, which rounds to 0, and 0 has no sign to preserve — demanding
            // `signum` equality there would be asserting that the function
            // returns -0, which is not a thing an i32 can be.
            if value != 0 {
                assert_eq!(value.signum(), step.signum(), "sign flipped at {step}");
            }
            previous = value;
        }
    }

    #[test]
    fn sub_pixel_coordinates_round_to_zero_rather_than_to_one() {
        // The other half of the above, stated directly: rounding is to the
        // nearest pixel, not "away from zero". A click 0.1px off should not
        // become a whole pixel away.
        assert_eq!(css_to_physical(0.1, 96), 0);
        assert_eq!(css_to_physical(-0.1, 96), 0);
        assert_eq!(css_to_physical(0.4, 96), 0);
        assert_eq!(css_to_physical(0.6, 96), 1);
    }

    #[test]
    fn rounding_is_symmetric_about_zero() {
        // Half away from zero on both sides, so a click 1.5px left of centre and
        // one 1.5px right of centre land equidistant.
        assert_eq!(css_to_physical(-1.5, 96), -2);
        assert_eq!(css_to_physical(1.5, 96), 2);
    }

    #[test]
    fn a_length_is_never_negative() {
        // `SetWindowPos` with a negative width is a silent no-op, so a negative
        // box measurement must not survive the conversion.
        assert_eq!(css_length_to_physical(-100.0, 192), 200);
        assert_eq!(css_length_to_physical(0.0, 192), 0);
    }

    #[test]
    fn client_to_screen_adds_the_window_origin_after_scaling() {
        // A page at CSS (10, 20) in a window whose client area starts at screen
        // (300, 400), at 150%: physical (315, 430).
        assert_eq!(client_to_screen(10.0, 20.0, 144, (300, 400)), (315, 430));
    }

    #[test]
    fn an_assumed_dpi_is_visibly_an_assumption() {
        // The point of carrying `DpiSource` is that a guess is distinguishable
        // from a measurement. If these were equal, a caller could not refuse to
        // act on a possibly-scaled display.
        assert_ne!(DpiSource::Assumed.dpi(), DpiSource::Measured(144).dpi());
        assert!(!DpiSource::Assumed.is_measured());
        assert!(DpiSource::Measured(144).is_measured());
    }

    #[test]
    fn the_outcome_distinguishes_the_os_path_from_a_fallback() {
        let ok = CursorOutcome::os(10, 20);
        assert_eq!(ok.cursor, "os");
        assert_eq!(ok.cursor_fallback_reason, None);

        let fell = CursorOutcome::fallback(CursorError::NotForeground);
        assert_eq!(fell.cursor, "cdp-fallback");
        assert_eq!(fell.cursor_fallback_reason, Some("CURSOR_NOT_FOREGROUND"));
    }

    #[test]
    fn a_refused_outcome_carries_no_fallback_reason() {
        // Built by hand rather than via `CursorOutcome::fallback`, to pin that
        // even a mis-wired caller cannot produce an outcome that both refuses
        // and advertises a fallback.
        let refused = CursorOutcome {
            x: 0,
            y: 0,
            cursor: "cdp-fallback",
            cursor_fallback_reason: CursorError::Ownership.fallback_reason(),
        };
        assert_eq!(refused.cursor_fallback_reason, None);
    }

    // ── the report that reaches the agent and the panel (§8.5) ──

    #[test]
    fn the_report_names_the_path_and_the_point_on_the_os_route() {
        let report = report_for_point((10.0, 20.0), (300, 400), DpiSource::Measured(144));
        assert_eq!(report.cursor, "os");
        assert!(report.used_os_cursor());
        assert_eq!(report.cursor_fallback_reason, None);
        // 10 CSS px at 150% is 15 physical, plus the 300px client origin.
        assert_eq!(
            report.screen_point,
            Some(ScreenPoint { x: 315, y: 430 }),
            "the report must carry the converted point, not the raw CSS one"
        );
        assert_eq!(report.dpi.unwrap().value, 144);
        assert!(report.dpi.unwrap().measured);
    }

    #[test]
    fn the_report_marks_an_assumed_dpi_as_unmeasured() {
        // The agent has to be able to tell "we measured 144" from "we assumed
        // 96", because only one of those is safe to click with.
        let report = report_for_point((0.0, 0.0), (0, 0), DpiSource::Assumed);
        assert_eq!(report.dpi.unwrap().value, BASE_DPI);
        assert!(
            !report.dpi.unwrap().measured,
            "an assumed DPI must not be reported as measured"
        );
    }

    #[test]
    fn a_fallback_report_carries_no_point_because_nothing_moved() {
        let report = CursorReport::fallback(CursorError::UserInterrupted);
        assert_eq!(report.cursor, "cdp-fallback");
        assert!(!report.used_os_cursor());
        assert_eq!(report.cursor_fallback_reason, Some("CURSOR_USER_INTERRUPTED"));
        assert_eq!(
            report.screen_point, None,
            "a fallback moved no cursor, so there is no screen point to report"
        );
    }

    #[test]
    fn every_fallback_guard_is_named_in_the_report() {
        // "cdp-fallback" alone tells the agent and the user nothing about why.
        // A fallback with no reason is indistinguishable from a bug.
        for reason in [
            CursorError::NotForeground,
            CursorError::ForegroundChanged,
            CursorError::UserInterrupted,
            CursorError::DpiUnavailable,
            CursorError::DispatchFailed,
        ] {
            let report = CursorReport::fallback(reason);
            assert_eq!(
                report.cursor_fallback_reason,
                Some(reason.code()),
                "{} lost its name in the report",
                reason.code()
            );
        }
    }

    #[test]
    fn a_refused_action_reports_no_reason_and_no_point() {
        // Reported rather than dropped so the shape is exercised, but it must
        // not look like a fallback the caller could act on.
        let report = CursorReport::fallback(CursorError::Ownership);
        assert_eq!(report.cursor_fallback_reason, None);
        assert_eq!(report.screen_point, None);
    }

    #[test]
    fn the_report_serialises_the_fields_the_typescript_declares() {
        // The TS `BrowserCommandResult` declares `cursor`, `cursorFallbackReason`,
        // `screenPoint` and `dpi`. A rename on one side and not the other
        // produces a panel that silently shows "no cursor information" forever.
        let wire = serde_json::to_value(report_for_point(
            (10.0, 20.0),
            (300, 400),
            DpiSource::Measured(144),
        ))
        .unwrap();
        assert_eq!(wire["cursor"], "os");
        assert_eq!(wire["screenPoint"]["x"], 315);
        assert_eq!(wire["dpi"]["value"], 144);
        assert_eq!(wire["dpi"]["measured"], true);
        assert!(
            wire.get("cursorFallbackReason").is_none(),
            "the OS path must omit the reason rather than send null"
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_input_struct_is_the_size_sendinput_expects() {
        // `SendInput` rejects the whole call when `cbSize` disagrees with the
        // struct, and it reports that as "zero events sent" — which would look
        // like a UIPI block and send us down the fallback path on every click.
        assert_eq!(std::mem::size_of::<os::INPUT>(), 40);
        assert_eq!(std::mem::size_of::<os::MOUSEINPUT>(), 32);
        assert_eq!(std::mem::size_of::<os::POINT>(), 8);
    }

    #[cfg(windows)]
    #[test]
    fn absolute_coordinates_are_normalised_against_the_virtual_desktop() {
        // Measured against the *real* virtual desktop rather than an assumed
        // 1920x1080. Hardcoding the size would make this test pass only on a
        // machine with that exact resolution — and it did: the first run failed
        // at 40986 instead of ~32767 because this desktop is 1536 wide.
        let (origin_x, origin_y, width, height) = os::virtual_screen();
        assert!(width > 1 && height > 1, "degenerate virtual desktop");

        let (left, top) = os::normalize(origin_x, origin_y);
        assert_eq!((left, top), (0, 0), "the origin must map to 0,0");

        let (right, bottom) = os::normalize(origin_x + width - 1, origin_y + height - 1);
        assert_eq!(right, 65_535, "the far right edge must be 65535");
        assert_eq!(bottom, 65_535, "the far bottom edge must be 65535");

        let (mid_x, mid_y) = os::normalize(origin_x + width / 2, origin_y + height / 2);
        assert!(
            (32_000..=33_500).contains(&mid_x),
            "the horizontal midpoint should be near 32767, got {mid_x}"
        );
        assert!(
            (32_000..=33_500).contains(&mid_y),
            "the vertical midpoint should be near 32767, got {mid_y}"
        );
    }

    #[cfg(windows)]
    #[test]
    fn normalisation_clamps_off_screen_coordinates() {
        // A window dragged half off the left edge produces negative
        // coordinates; `i32` truncation would wrap them to huge positives and
        // send the pointer to the opposite side of the screen.
        let (origin_x, origin_y, _, _) = os::virtual_screen();
        let (x, y) = os::normalize(origin_x - 500, origin_y - 500);
        assert!(x >= 0 && x <= 65_535, "x out of range: {x}");
        assert!(y >= 0 && y <= 65_535, "y out of range: {y}");

        // And past the far edge, rather than wrapping back to the start.
        let (x, y) = os::normalize(origin_x + 100_000, origin_y + 100_000);
        assert_eq!((x, y), (65_535, 65_535));
    }
}
