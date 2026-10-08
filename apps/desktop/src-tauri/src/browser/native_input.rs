//! Native input attribution for the hosted Chromium window.
//!
//! The page-level trusted-input marker (`poll_human_marker` in
//! `chromium_host.rs`) only sees input inside web content. Clicks on the
//! browser's own chrome — tab strip, omnibox, menus — never reach the page,
//! so they were invisible to the ownership model. This module installs a
//! window subclass on the hosted Chromium HWND and classifies native input:
//!
//! - `WM_LBUTTONDOWN` / `WM_POINTERDOWN` / `WM_KEYDOWN` are **deliberate**:
//!   a person meant to do that.
//! - `WM_MOUSEWHEEL` / `WM_POINTER_UPDATE` are **incidental**: never enough
//!   alone, same rule as the page marker.
//!
//! A deliberate signal outside the agent's suppression window promotes the
//! tab to `Owner::User` via `chromium_host::observe_native_input`, exactly
//! the promotion rule `interaction.rs` already implements.

#![cfg(windows)]

use std::sync::Arc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEWHEEL};

/// Pointer input messages arrive as WM_POINTER*; the windows crate does not
/// export all of them as constants, so they are pinned here by value (the
/// values are stable Win32 ABI constants).
const WM_POINTER_DOWN: u32 = 0x024B;
const WM_POINTER_UPDATE: u32 = 0x0241;

/// Subclass id. A stable cookie; the host Arc rides in the reference-data
/// slot.
const SUBCLASS_ID: u32 = 0x0C7A_B15;

/// Install the native input observer on the hosted Chromium window. Called
/// once, right after HWND attach succeeds in `ensure()`.
pub fn install(
    host: Arc<crate::browser::chromium_host::Shared>,
    hwnd: HWND,
) -> Result<(), String> {
    // The Arc rides in dwRefData; the subclass proc owns a raw pointer to it
    // for the lifetime of the window. The Arc is leaked here on purpose: the
    // host outlives the browser window by design (Shared is process-global),
    // and removing the subclass would only race the pump.
    let host_raw = Arc::into_raw(host);
    let ok = unsafe {
        SetWindowSubclass(
            hwnd,
            Some(subclass_proc as _),
            SUBCLASS_ID as usize,
            host_raw as usize,
        )
    };
    if ok.as_bool() {
        Ok(())
    } else {
        Err("SetWindowSubclass failed".to_string())
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uidsubclass: usize,
    dw_ref_data: usize,
) -> LRESULT {
    // dwRefData is the leaked Arc from `install`. Reconstruct a reference
    // (not an owned Arc) for the duration of this call only.
    if dw_ref_data != 0 {
        // SAFETY: install() wrote a valid Arc::into_raw pointer; the host
        // outlives the subclassed window, and the pointer is never mutated.
        let host = unsafe { &*(dw_ref_data as *const Arc<crate::browser::chromium_host::Shared>) };
        let signal = match msg {
            m if m == WM_LBUTTONDOWN || m == WM_POINTER_DOWN || m == WM_KEYDOWN => {
                Some(crate::browser::interaction::InputSignal::Deliberate)
            }
            m if m == WM_MOUSEWHEEL || m == WM_POINTER_UPDATE => {
                Some(crate::browser::interaction::InputSignal::Incidental)
            }
            _ => None,
        };
        if let Some(signal) = signal {
            crate::browser::chromium_host::observe_native_input(host, signal);
        }
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}
