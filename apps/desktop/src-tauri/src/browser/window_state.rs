//! Window intelligence (§8.2, §8.3) — remember where the browser was, and
//! make sure it is still reachable.
//!
//! ## The two failures this exists to prevent
//!
//! **The window is off-screen.** The user parks Chromium on a second monitor,
//! unplugs it, and comes back to find the browser running somewhere they cannot
//! see or reach. Not crashed — just gone. Worse, the *agent* still has it, so it
//! keeps clicking a page nobody can see, and the panel shows actions succeeding
//! on a window that is not on the desk.
//!
//! **Focus does not transfer.** `SetForegroundWindow` is Windows-restricted: it
//! fails unless the calling process owns the current foreground window or was
//! started by it. So "focus the browser" silently does nothing, the
//! `foreground` guard in [`crate::browser::cursor`] then fails, and every
//! action degrades to a CDP fallback for a reason that has nothing to do with
//! CDP. `allow_set_foreground_window` and `attach_thread_input` exist to make
//! the transfer actually work.
//!
//! ## Pure by construction
//!
//! Everything except the two `extern` calls is a function of its arguments, so
//! the clamping and recovery rules are tested exhaustively. Those rules have real
//! edge cases — a window entirely inside a gap between non-adjacent monitors, a
//! window larger than every monitor, a monitor that appears *smaller* than the
//! window — and they are exactly the cases that never reproduce on demand.
//!
//! ## Why clamping moves rather than resizes
//!
//! When a window has to be recovered, only its position is changed. Its size is
//! the user's, and silently resizing a window because a monitor was unplugged
//! would be a worse surprise than the one being fixed. The sole exception is a
//! window larger than the monitor union, where keeping the size would leave it
//! unreachable on the far side.

use std::collections::BTreeMap;

/// An axis-aligned rectangle in physical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    pub fn bottom(&self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    /// Area of the overlap with `other`, in square pixels.
    ///
    /// `u64` throughout: two 8K monitors side by side overflow `i32` area, and
    /// an overflow here would wrap to a small positive number and make a
    /// fully-off-screen window look partially visible.
    pub fn intersection_area(&self, other: &Rect) -> u64 {
        let left = i64::from(self.x).max(i64::from(other.x));
        let top = i64::from(self.y).max(i64::from(other.y));
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= left || bottom <= top {
            0
        } else {
            (right - left) as u64 * (bottom - top) as u64
        }
    }

    /// Whether any part of this rectangle is inside `other`.
    pub fn intersects(&self, other: &Rect) -> bool {
        self.intersection_area(other) > 0
    }
}

/// The union of every attached monitor, in physical screen pixels.
///
/// Coordinates are signed and the origin is the primary monitor's top-left, so
/// a monitor to the *left* of or *above* the primary has a negative origin. Any
/// code that treats these as unsigned will clamp a left-hand monitor to zero and
/// put the window on the wrong monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorUnion {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl MonitorUnion {
    pub fn width(&self) -> i64 {
        i64::from(self.right) - i64::from(self.left)
    }

    pub fn height(&self) -> i64 {
        i64::from(self.bottom) - i64::from(self.top)
    }

    pub fn to_rect(&self) -> Rect {
        Rect::new(
            self.left,
            self.top,
            self.width().max(0) as u32,
            self.height().max(0) as u32,
        )
    }

    /// Build the union from a set of monitor rectangles.
    ///
    /// An empty set yields `None` rather than a degenerate zero rect: with no
    /// monitors there is no valid placement, and inventing `(0,0,0,0)` would
    /// clamp every window to a 0x0 rect.
    pub fn from_monitors(monitors: &[Rect]) -> Option<MonitorUnion> {
        let first = monitors.first()?;
        let mut left = i64::from(first.x);
        let mut top = i64::from(first.y);
        let mut right = first.right();
        let mut bottom = first.bottom();
        for monitor in &monitors[1..] {
            left = left.min(i64::from(monitor.x));
            top = top.min(i64::from(monitor.y));
            right = right.max(monitor.right());
            bottom = bottom.max(monitor.bottom());
        }
        Some(MonitorUnion {
            left: clamp_i32(left),
            top: clamp_i32(top),
            right: clamp_i32(right),
            bottom: clamp_i32(bottom),
        })
    }
}

fn clamp_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// How much of a window has to stay reachable for the user to be able to drag
/// it back.
///
/// Not "any part": a 2px sliver at the extreme edge of a monitor is not
/// grabbable in practice, and a window restored to "barely technically visible"
/// is indistinguishable from the bug this module fixes. This is roughly a
/// window title bar plus its border.
pub const MIN_VISIBLE_WIDTH: u32 = 120;
pub const MIN_VISIBLE_HEIGHT: u32 = 64;

/// Result of trying to keep a window reachable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// Already reachable; the caller should not touch the window. Returning
    /// this instead of the input rect is what stops the window from being
    /// re-positioned on every poll.
    Unchanged,
    /// The window has to move to this rectangle.
    Move(Rect),
    /// The window is larger than the monitor union and has to be resized as
    /// well as moved. Reported separately because a resize the user did not ask
    /// for deserves to be visible in a log.
    MoveAndResize(Rect),
}

impl Placement {
    pub fn rect(&self) -> Option<Rect> {
        match self {
            Placement::Unchanged => None,
            Placement::Move(rect) | Placement::MoveAndResize(rect) => Some(*rect),
        }
    }
}

/// Work out where a window has to be so the user can still reach it.
///
/// Pure, so the rules below are tested directly rather than by arranging a
/// monitor topology.
pub fn plan_placement(
    window: Rect,
    monitors: &MonitorUnion,
    minimum: (u32, u32),
) -> Placement {
    let (min_width, min_height) = minimum;
    let bounds = monitors.to_rect();

    // A window larger than the union cannot be fully contained, so containment
    // is not the goal - reachability is. Sizing it down is the only way to make
    // the bottom-right corner grabbable, and it is the one case where the user's
    // chosen size is overridden.
    let too_wide = i64::from(window.width) > monitors.width();
    let too_tall = i64::from(window.height) > monitors.height();
    if too_wide || too_tall {
        let width = (i64::from(window.width)).min(monitors.width()).max(1) as u32;
        let height = (i64::from(window.height)).min(monitors.height()).max(1) as u32;
        // Clamp the position too: shrinking the window does not help if its
        // origin is still three monitors to the left.
        let x = i64::from(window.x)
            .clamp(i64::from(monitors.left), i64::from(monitors.right) - i64::from(width))
            as i32;
        let y = i64::from(window.y)
            .clamp(i64::from(monitors.top), i64::from(monitors.bottom) - i64::from(height))
            as i32;
        return Placement::MoveAndResize(Rect::new(x, y, width, height));
    }

    if is_reachable(window, &bounds, min_width, min_height) {
        return Placement::Unchanged;
    }

    // Clamp the origin into the range that guarantees a reachable minimum.
    //
    // This replaces a chain of "is it entirely left / entirely right / merely
    // straddling" branches, which had a hole: a window overlapping the right
    // edge by 2px is none of those three, so it fell through every branch and
    // was reported as `Unchanged` - a window restored to "technically visible"
    // and practically lost. A clamp has no hole, because every position inside
    // the range satisfies the reachability test by construction.
    //
    // Clamping rather than snapping to a fixed edge keeps the window as close to
    // where the user left it as the constraint allows.
    //
    // The requirement is capped at the window's own size: a window narrower than
    // `min_width` can never show that much, and asking for it anyway would
    // invert the clamp range and throw the window to the far side.
    let need_w = i64::from(min_width.min(window.width));
    let need_h = i64::from(min_height.min(window.height));
    let x = i64::from(window.x).clamp(
        i64::from(monitors.left),
        i64::from(monitors.right) - need_w,
    );
    let y = i64::from(window.y).clamp(
        i64::from(monitors.top),
        i64::from(monitors.bottom) - need_h,
    );

    let moved = Rect::new(clamp_i32(x), clamp_i32(y), window.width, window.height);
    if moved == window {
        Placement::Unchanged
    } else {
        Placement::Move(moved)
    }
}

/// Whether enough of `window` is inside `bounds` for the user to grab it.
///
/// The test is on the **overlap area**, not on whether the window intersects at
/// all. A 2px sliver at the extreme edge of a monitor intersects, and is not
/// grabbable — a window restored to "barely technically visible" is
/// indistinguishable from the bug this module exists to fix, wearing a "fixed"
/// label.
fn is_reachable(window: Rect, bounds: &Rect, min_width: u32, min_height: u32) -> bool {
    let left = i64::from(window.x).max(i64::from(bounds.x));
    let top = i64::from(window.y).max(i64::from(bounds.y));
    let right = window.right().min(i64::from(bounds.x) + i64::from(bounds.width));
    let bottom = window.bottom().min(i64::from(bounds.y) + i64::from(bounds.height));
    (right - left) >= i64::from(min_width) && (bottom - top) >= i64::from(min_height)
}

/// Per-session window placement.
///
/// Keyed by session id so two browser sessions in one app do not fight over one
/// window position, and so closing a session can drop its entry rather than
/// leaving a stale rect to be restored into a different session later.
#[derive(Debug, Default)]
pub struct WindowStates {
    states: BTreeMap<String, Rect>,
}

impl WindowStates {
    pub fn new() -> Self {
        WindowStates {
            states: BTreeMap::new(),
        }
    }

    /// The remembered bounds for a session, if any.
    pub fn get(&self, session_id: &str) -> Option<Rect> {
        self.states.get(session_id).copied()
    }

    /// Remember a position, clamped against the monitors attached *now*.
    ///
    /// Clamping on write rather than only on read is deliberate: a stale rect
    /// that is off-screen should not be readable by anything that forgets to
    /// check, and the monitor topology at restore time is the topology that
    /// matters.
    ///
    /// Returns `None` when there are no monitors to clamp against, leaving any
    /// remembered rect untouched — a machine mid-hotplug should not have its
    /// remembered position destroyed by a transient empty reading.
    pub fn remember(
        &mut self,
        session_id: &str,
        rect: Rect,
        monitors: &[Rect],
    ) -> Option<Rect> {
        let union = MonitorUnion::from_monitors(monitors)?;
        let placed = plan_placement(rect, &union, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT))
            .rect()
            .unwrap_or(rect);
        self.states.insert(session_id.to_string(), placed);
        Some(placed)
    }

    /// The remembered bounds and what, if anything, must be done about them.
    ///
    /// `None` means **nothing remembered** — the caller should pick a default
    /// placement. `Some(Placement::Unchanged)` means remembered *and already
    /// reachable* — the caller must not touch the window, or it will be
    /// re-positioned on every poll. Collapsing those two into one `Option<Rect>`
    /// is the bug this signature exists to prevent: the first asks for a
    /// placement, the second must not produce one.
    pub fn ensure_visible(&self, session_id: &str, monitors: &[Rect]) -> Option<Placement> {
        let union = MonitorUnion::from_monitors(monitors)?;
        let rect = *self.states.get(session_id)?;
        Some(plan_placement(
            rect,
            &union,
            (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT),
        ))
    }

    /// Drop a session's remembered position.
    pub fn forget(&mut self, session_id: &str) {
        self.states.remove(session_id);
    }

    /// Drop every session whose id is not in `live`.
    ///
    /// Called when sessions close, so a long-lived app does not accumulate a
    /// rect for every session it has ever run.
    pub fn retain_live(&mut self, live: &[&str]) {
        self.states.retain(|id, _| live.contains(&id.as_str()));
    }

    pub fn len(&self) -> usize {
        self.states.len()
    }

    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }
}

#[cfg(windows)]
mod win {
    //! The `extern "system"` additions for §8.2. Self-contained for the same
    //! reason as `cursor.rs`'s: the focus and monitor calls are a different
    //! concern from the rest of `runtime.rs`'s window plumbing, and they need
    //! their own tests.

    use super::{MonitorUnion, Rect};

    pub type HMONITOR = isize;
    pub type HDC = isize;

    /// `POINT` from `windef.h`.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }

    /// `RECT` from `windef.h`. Note the sign: a monitor to the left of or above
    /// the primary has a negative origin.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    /// `MONITORINFO` from `winuser.h`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    #[allow(non_snake_case)]
    pub struct MONITORINFO {
        pub cbSize: u32,
        pub rcMonitor: RECT,
        pub rcWork: RECT,
        pub dwFlags: u32,
    }

    #[allow(dead_code)]
    pub const MONITORINFOF_PRIMARY: u32 = 1;
    pub const SW_RESTORE: i32 = 9;
    /// `SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE`, the flags
    /// `runtime.rs::set_window_bounds` already uses. Repeated here so this
    /// module can move a window without depending on that one's internals.
    pub const SWP_NOSIZE: u32 = 0x0001;
    pub const SWP_NOZORDER: u32 = 0x0004;
    pub const SWP_NOACTIVATE: u32 = 0x0010;

    impl RECT {
        pub fn to_rect(self) -> Rect {
            Rect::new(
                self.left,
                self.top,
                (i64::from(self.right) - i64::from(self.left)).max(0) as u32,
                (i64::from(self.bottom) - i64::from(self.top)).max(0) as u32,
            )
        }
    }

    extern "system" {
        #[allow(dead_code)]
        pub fn MonitorFromPoint(point: POINT, flags: u32) -> HMONITOR;
        pub fn GetMonitorInfoW(monitor: HMONITOR, info: *mut MONITORINFO) -> i32;
        pub fn EnumDisplayMonitors(
            dc: HDC,
            clip: *const RECT,
            callback: unsafe extern "system" fn(HMONITOR, HDC, *const RECT, isize) -> i32,
            data: isize,
        ) -> i32;
        pub fn GetWindowRect(window: isize, rect: *mut RECT) -> i32;
        pub fn ScreenToClient(window: isize, point: *mut POINT) -> i32;
        pub fn AttachThreadInput(from: u32, to: u32, attach: i32) -> i32;
        pub fn GetCurrentThreadId() -> u32;
        pub fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
        pub fn AllowSetForegroundWindow(process_id: u32) -> i32;
        pub fn SetWindowPos(
            window: isize,
            insert_after: isize,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> i32;
        pub fn ShowWindow(window: isize, command: i32) -> i32;
        pub fn SetForegroundWindow(window: isize) -> i32;
    }

    pub fn monitor_rect(monitor: HMONITOR) -> Option<MonitorUnion> {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT::default(),
            rcWork: RECT::default(),
            dwFlags: 0,
        };
        // SAFETY: `info` is a live, correctly sized MONITORINFO and `cbSize` is
        // set from the type, which is what the API requires.
        let ok = unsafe { GetMonitorInfoW(monitor, &mut info) } != 0;
        ok.then(|| MonitorUnion {
            left: info.rcMonitor.left,
            top: info.rcMonitor.top,
            right: info.rcMonitor.right,
            bottom: info.rcMonitor.bottom,
        })
    }

    /// Every attached monitor.
    ///
    /// `EnumDisplayMonitors` rather than `MonitorFromPoint` because the latter
    /// only ever answers about one monitor, and the whole point is a union that
    /// may span several.
    pub fn all_monitors() -> Vec<MonitorUnion> {
        struct Collect {
            found: Vec<MonitorUnion>,
        }
        unsafe extern "system" fn visit(
            monitor: HMONITOR,
            _dc: HDC,
            _clip: *const RECT,
            data: isize,
        ) -> i32 {
            let collect = &mut *(data as *mut Collect);
            if let Some(rect) = monitor_rect(monitor) {
                collect.found.push(rect);
            }
            1 // keep enumerating
        }
        let mut collect = Collect { found: Vec::new() };
        // SAFETY: `visit` is a valid callback with the signature
        // `EnumDisplayMonitors` expects, and `data` points at a live `Collect`
        // that outlives the call because the enumeration is synchronous.
        unsafe {
            EnumDisplayMonitors(0, std::ptr::null(), visit, &mut collect as *mut Collect as isize);
        }
        collect.found
    }

    pub fn window_rect(window: isize) -> Option<MonitorUnion> {
        let mut rect = RECT::default();
        // SAFETY: `rect` is a live RECT.
        let ok = unsafe { GetWindowRect(window, &mut rect) } != 0;
        ok.then(|| MonitorUnion {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        })
    }

    /// The window's own bounds as a `Rect`, for the placement planner.
    pub fn window_bounds(window: isize) -> Option<Rect> {
        let mut rect = RECT::default();
        // SAFETY: `rect` is a live RECT.
        let ok = unsafe { GetWindowRect(window, &mut rect) } != 0;
        ok.then(|| rect.to_rect())
    }

    pub fn move_window(window: isize, x: i32, y: i32) -> bool {
        // SAFETY: six integers, no memory effects.
        unsafe { SetWindowPos(window, 0, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) != 0 }
    }

    /// Convert a screen point to the window's client area.
    pub fn screen_to_client(window: isize, point: POINT) -> Option<POINT> {
        let mut point = point;
        // SAFETY: `point` is a live POINT.
        (unsafe { ScreenToClient(window, &mut point) } != 0).then_some(point)
    }

    /// Focus a window, working around the `SetForegroundWindow` restriction.
    ///
    /// The restriction: the call only succeeds if the caller owns the current
    /// foreground window, or was started by it. Neither holds for a background
    /// agent trying to focus a browser it launched earlier. The two escape
    /// hatches are `AllowSetForegroundWindow` (the *foreground* process grants
    /// us the right) and `AttachThreadInput` (we borrow the foreground thread's
    /// input queue, so our call is treated as coming from it).
    ///
    /// `AttachThreadInput` is released in every path, including the error ones.
    /// Leaking a thread attachment is a process-wide side effect that outlives
    /// the call, and the usual symptom - input going to the wrong window - shows
    /// up somewhere else entirely.
    pub fn focus_window(window: isize) -> Result<(), String> {
        const FAIL: &str = "BROWSER_WINDOW_OPERATION_FAILED";

        // SAFETY: no arguments, cannot fail.
        let our_thread = unsafe { GetCurrentThreadId() };
        let mut process = 0u32;
        // SAFETY: `process` is a live u32.
        let their_thread = unsafe { GetWindowThreadProcessId(window, &mut process) };
        if their_thread == 0 {
            return Err(FAIL.into());
        }
        if our_thread == their_thread {
            // Already on the right thread; no attachment needed, and attaching a
            // thread to itself is documented as undefined.
            return if unsafe { SetForegroundWindow(window) } != 0 {
                Ok(())
            } else {
                Err(FAIL.into())
            };
        }

        // SAFETY: two thread ids and a BOOL. Failure leaves both threads
        // unattached, which is the state we started in.
        let attached = unsafe { AttachThreadInput(our_thread, their_thread, 1) } != 0;
        // SAFETY: as above; passing 0 detaches.
        let result = unsafe {
            let _ = ShowWindow(window, SW_RESTORE);
            SetForegroundWindow(window) != 0
        };
        if attached {
            // SAFETY: as above.
            unsafe {
                AttachThreadInput(our_thread, their_thread, 0);
            }
        }

        if result {
            Ok(())
        } else {
            // Try the other route before giving up: ask the current foreground
            // process to permit us.
            // SAFETY: a pid, or 0 for "the foreground process".
            let permitted = unsafe { AllowSetForegroundWindow(0) } != 0;
            if permitted && unsafe { SetForegroundWindow(window) } != 0 {
                Ok(())
            } else {
                Err(FAIL.into())
            }
        }
    }
}

#[cfg(windows)]
pub use win::{
    all_monitors, focus_window, monitor_rect, move_window, screen_to_client, window_bounds,
    window_rect,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// One 1920x1080 monitor at the origin - the common case.
    fn single_monitor() -> Vec<Rect> {
        vec![Rect::new(0, 0, 1920, 1080)]
    }

    /// Primary at the origin with a second monitor to its right, which is the
    /// layout that produces the `+1920` origins the clamping has to respect.
    fn dual_monitor() -> Vec<Rect> {
        vec![Rect::new(0, 0, 1920, 1080), Rect::new(1920, 0, 2560, 1440)]
    }

    #[test]
    fn a_window_inside_the_monitor_is_left_alone() {
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let window = Rect::new(100, 100, 800, 600);
        assert_eq!(
            plan_placement(window, &union, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)),
            Placement::Unchanged,
            "a reachable window must not be moved; moving it would fight the user on every poll"
        );
    }

    #[test]
    fn reachability_is_decided_exactly_at_the_minimum_visible_size() {
        // The threshold, from both sides. "Overlapping the monitor" is not the
        // rule; "at least MIN_VISIBLE_WIDTH x MIN_VISIBLE_HEIGHT of the window
        // is on a monitor" is. Pinning the boundary keeps a future change to
        // either constant from silently moving it.
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let minimum = (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT);

        // Exactly `MIN_VISIBLE_WIDTH` visible: reachable, left alone.
        let exactly_enough = Rect::new(1920 - MIN_VISIBLE_WIDTH as i32, 100, 800, 600);
        assert_eq!(
            plan_placement(exactly_enough, &union, minimum),
            Placement::Unchanged,
            "a window showing exactly the minimum is still grabbable"
        );

        // One pixel less: not reachable, and pulled in to exactly the minimum.
        let one_short = Rect::new(1920 - MIN_VISIBLE_WIDTH as i32 + 1, 100, 800, 600);
        match plan_placement(one_short, &union, minimum) {
            Placement::Move(moved) => assert_eq!(moved.x, 1920 - MIN_VISIBLE_WIDTH as i32),
            other => panic!("expected a move, got {other:?}"),
        }
    }

    #[test]
    fn a_window_hanging_off_the_bottom_edge_is_still_reachable() {
        // Deliberately parked half-off. The user can grab it, and yanking it
        // back would override a choice they made.
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let window = Rect::new(1800, 900, 800, 600);
        assert_eq!(
            plan_placement(window, &union, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)),
            Placement::Unchanged
        );
    }

    #[test]
    fn a_window_parked_on_a_disconnected_monitor_is_brought_back() {
        // The headline bug: the window was at x=2000 on a second monitor, that
        // monitor is unplugged, and now nothing is visible.
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let window = Rect::new(2000, 300, 1280, 800);
        match plan_placement(window, &union, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)) {
            Placement::Move(moved) => {
                let reachable = Rect::new(
                    moved.x,
                    moved.y,
                    MIN_VISIBLE_WIDTH,
                    MIN_VISIBLE_HEIGHT,
                );
                assert!(
                    union.to_rect().intersects(&reachable),
                    "recovered window is still unreachable at {moved:?}"
                );
            }
            other => panic!("expected a move, got {other:?}"),
        }
    }

    #[test]
    fn recovery_keeps_the_windows_size() {
        // The user's chosen size is theirs. Resizing on recovery would be a
        // worse surprise than the one being fixed.
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let window = Rect::new(2000, 300, 1280, 800);
        match plan_placement(window, &union, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)) {
            Placement::Move(moved) => {
                assert_eq!((moved.width, moved.height), (1280, 800));
            }
            other => panic!("expected a move, not a resize, got {other:?}"),
        }
    }

    #[test]
    fn a_window_larger_than_every_monitor_is_shrunk_because_it_cannot_be_reached() {
        // Containment is impossible here, so keeping the size would leave the
        // bottom-right corner permanently off the desk. This is the one case
        // where the user's size is overridden, and it is reported as
        // `MoveAndResize` so a log can show it happened.
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let window = Rect::new(0, 0, 3000, 2000);
        match plan_placement(window, &union, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)) {
            Placement::MoveAndResize(fitted) => {
                assert!(i64::from(fitted.width) <= union.width());
                assert!(i64::from(fitted.height) <= union.height());
            }
            other => panic!("expected a resize, got {other:?}"),
        }
    }

    #[test]
    fn a_window_above_the_monitors_comes_back_down() {
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let window = Rect::new(200, -900, 800, 600);
        match plan_placement(window, &union, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)) {
            Placement::Move(moved) => assert_eq!(moved.y, 0, "should land on the top edge"),
            other => panic!("expected a move, got {other:?}"),
        }
    }

    #[test]
    fn a_window_off_the_left_is_brought_back_from_the_left() {
        // A monitor to the *left* of the primary has a negative origin. If the
        // clamping treated coordinates as unsigned, this would clamp to 0 and
        // the window would jump monitors instead of recovering.
        let monitors = vec![Rect::new(0, 0, 1920, 1080), Rect::new(-2560, 0, 2560, 1440)];
        let union = MonitorUnion::from_monitors(&monitors).unwrap();
        assert_eq!(union.left, -2560, "a left-hand monitor must extend the union leftwards");

        // Now unplug it: the window is left of the new union's left edge.
        let only_primary = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let window = Rect::new(-2000, 200, 800, 600);
        match plan_placement(window, &only_primary, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)) {
            Placement::Move(moved) => {
                assert_eq!(moved.x, 0, "should land on the left edge of the remaining monitor");
            }
            other => panic!("expected a move, got {other:?}"),
        }
    }

    #[test]
    fn a_two_pixel_sliver_counts_as_unreachable() {
        // Technically intersecting, practically not grabbable. Treating this as
        // reachable would leave the user with the exact bug this module exists
        // to fix, wearing a "fixed" label.
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let window = Rect::new(1918, 500, 800, 600); // 2px of overlap
        assert_ne!(
            plan_placement(window, &union, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)),
            Placement::Unchanged,
            "a 2px sliver is not reachable"
        );
    }

    #[test]
    fn the_minimum_visible_corner_is_what_gets_checked() {
        // A window whose bottom-right corner is well off-screen but whose
        // top-left area is fully on-screen is reachable, and the user can drag
        // it. Requiring the *whole* window on-screen would move every window the
        // user deliberately parked half-off.
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let window = Rect::new(1500, 500, 800, 600);
        assert_eq!(
            plan_placement(window, &union, (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT)),
            Placement::Unchanged
        );
    }

    #[test]
    fn the_union_spans_every_monitor() {
        let union = MonitorUnion::from_monitors(&dual_monitor()).unwrap();
        assert_eq!(union.left, 0);
        assert_eq!(union.right, 4480);
        assert_eq!(union.width(), 4480);
    }

    #[test]
    fn no_monitors_means_no_placement_rather_than_a_degenerate_one() {
        // With no monitors, `(0,0,0,0)` would clamp every window to a 0x0 rect
        // and lose the user's remembered size.
        assert!(MonitorUnion::from_monitors(&[]).is_none());
    }

    #[test]
    fn remembered_bounds_are_clamped_on_write() {
        // Clamping only on read would leave an off-screen rect readable by
        // anything that forgets to check.
        let mut states = WindowStates::new();
        let placed = states
            .remember("s1", Rect::new(3000, 300, 800, 600), &single_monitor())
            .unwrap();
        assert!(placed.x < 1920, "expected a clamped x, got {placed:?}");

        // And a later read against the same monitor set reports "already fine",
        // because what stayed remembered is the clamped rect - not the original.
        assert_eq!(
            states.ensure_visible("s1", &single_monitor()),
            Some(Placement::Unchanged)
        );
    }

    #[test]
    fn remembering_with_no_monitors_leaves_the_state_untouched() {
        // A machine mid-hotplug reports zero monitors for a moment. That must
        // not destroy the remembered position.
        let mut states = WindowStates::new();
        let window = Rect::new(100, 100, 800, 600);
        states
            .remember("s1", window, &single_monitor())
            .unwrap();
        assert_eq!(states.remember("s1", window, &[]), None);
        assert_eq!(states.get("s1"), Some(window), "the rect must survive");
    }

    #[test]
    fn a_rect_is_remembered_per_session() {
        let mut states = WindowStates::new();
        states
            .remember("a", Rect::new(0, 0, 800, 600), &single_monitor())
            .unwrap();
        states
            .remember("b", Rect::new(500, 500, 800, 600), &single_monitor())
            .unwrap();
        assert_eq!(states.get("a").unwrap().x, 0);
        assert_eq!(states.get("b").unwrap().x, 500);

        states.forget("a");
        assert_eq!(states.get("a"), None);
        assert!(states.get("b").is_some(), "forgetting one session spares the other");
    }

    #[test]
    fn retaining_live_sessions_drops_the_rest() {
        // A long-lived app would otherwise accumulate a rect for every session
        // it has ever run.
        let mut states = WindowStates::new();
        for id in ["a", "b", "c"] {
            states
                .remember(id, Rect::new(0, 0, 800, 600), &single_monitor())
                .unwrap();
        }
        states.retain_live(&["b"]);
        assert_eq!(states.len(), 1);
        assert!(states.get("b").is_some());
    }

    #[test]
    fn nothing_remembered_is_distinct_from_nothing_to_move() {
        // The caller has to tell these apart: the first asks for a default
        // placement, the second must not re-place an existing window. Returning
        // `Option<Rect>` collapsed them, and a caller that treated `None` as
        // "place it somewhere sensible" would have re-homed every healthy
        // window on every poll.
        let mut states = WindowStates::new();
        assert_eq!(
            states.ensure_visible("missing", &single_monitor()),
            None,
            "nothing remembered must be distinguishable"
        );

        let window = Rect::new(100, 100, 800, 600);
        states.remember("s", window, &single_monitor()).unwrap();
        assert_eq!(
            states.ensure_visible("s", &single_monitor()),
            Some(Placement::Unchanged),
            "an already-reachable window needs no move, and that is not the same as unknown"
        );
    }

    #[test]
    fn ensure_visible_reports_a_move_for_an_unreachable_remembered_window() {
        // Remembered while a second monitor was attached, then read back after
        // it was unplugged.
        let mut states = WindowStates::new();
        states
            .remember("s", Rect::new(2000, 300, 800, 600), &dual_monitor())
            .unwrap();
        match states.ensure_visible("s", &single_monitor()) {
            Some(Placement::Move(moved)) => {
                assert!(moved.x < 1920, "expected a clamped x, got {moved:?}");
            }
            other => panic!("expected a move after the monitor was unplugged, got {other:?}"),
        }
    }

    #[test]
    fn recovery_is_idempotent() {
        // Applying the plan twice must not move the window again. A
        // non-idempotent recovery jitters the window on every poll, which is
        // worse than the original problem.
        let union = MonitorUnion::from_monitors(&single_monitor()).unwrap();
        let minimum = (MIN_VISIBLE_WIDTH, MIN_VISIBLE_HEIGHT);
        let window = Rect::new(2000, 300, 1280, 800);
        let once = plan_placement(window, &union, minimum)
            .rect()
            .expect("first pass must move");
        assert_eq!(
            plan_placement(once, &union, minimum),
            Placement::Unchanged,
            "a recovered window must stay put"
        );
    }

    #[test]
    fn intersection_area_survives_an_overflowing_monitor_pair() {
        // Two 8K monitors side by side overflow `i32` area. A wrapped result
        // would read as a small positive overlap and make a fully-off-screen
        // window look partially visible.
        let huge = Rect::new(0, 0, 7680, 4320);
        let other = Rect::new(7680, 0, 7680, 4320);
        assert_eq!(huge.intersection_area(&other), 0);
        assert_eq!(huge.intersection_area(&huge), 7680u64 * 4320u64);
    }

    #[cfg(windows)]
    #[test]
    fn the_real_monitor_topology_is_readable() {
        // Not asserting a specific number of monitors - the point is that the
        // enumeration returns a usable union on whatever this machine has, and
        // that it agrees with `EnumDisplayMonitors` rather than a hardcoded
        // 1920x1080.
        let monitors = all_monitors();
        assert!(!monitors.is_empty(), "no monitors reported at all");
        let union = MonitorUnion::from_monitors(
            &monitors
                .iter()
                .map(|m| m.to_rect())
                .collect::<Vec<_>>(),
        )
        .expect("a non-empty monitor list must produce a union");
        assert!(union.width() > 0 && union.height() > 0);
    }
}
