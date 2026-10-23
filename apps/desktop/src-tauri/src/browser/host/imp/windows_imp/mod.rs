use super::super::types::*;
pub use crate::browser::host::*;
pub(crate) use crate::ai::trace::ai_trace;
pub(crate) use crate::browser::region::{self, CssRect, PhysicalRect, RegionPlan, Viewport};
pub(crate) use crate::browser::dispatch::{
    self, Cancellation, FairQueue, PerceiveSlotGuard, PerceiveSlots, Priority, TabQueues,
};
pub(crate) use crate::browser::events::{self, DownloadState, PermissionDecision};
use crate::browser::interaction::{self, InputSignal, InteractionMonitor};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::time::Duration;
use tauri::webview::PlatformWebview;
use tauri::{Emitter as _, Manager as _};
use crate::browser::downloads;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2Controller,
    ICoreWebView2DownloadOperation, ICoreWebView2Environment, ICoreWebView2_4,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON, COREWEBVIEW2_DOWNLOAD_STATE,
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, COREWEBVIEW2_PERMISSION_KIND,
    COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
    COREWEBVIEW2_PERMISSION_STATE_DENY,
};
use webview2_com::{
    take_pwstr, CallDevToolsProtocolMethodCompletedHandler,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DocumentTitleChangedEventHandler, DownloadStartingEventHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler,
    StateChangedEventHandler,
};
use windows::core::{Interface as _, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

pub(crate) mod ui_thread;
pub(crate) mod tab;
pub(crate) mod shared_core;
pub(crate) mod lifecycle;
pub(crate) mod placement_cdp;
pub(crate) mod events_sync;
pub(crate) mod win32;
#[cfg(test)]
mod tests;

pub(crate) use ui_thread::*;
pub(crate) use tab::*;
pub(crate) use shared_core::*;
pub(crate) use lifecycle::*;
pub(crate) use placement_cdp::*;
pub(crate) use events_sync::*;
pub(crate) use win32::*;
