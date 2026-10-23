use super::{HostSessionInfo, TabInfo};
use crate::browser::region::{CssRect, PhysicalRect, RegionPlan};
use std::path::PathBuf;
use std::sync::Arc;

pub struct Shared;

impl Shared {
    pub fn new() -> Self {
        Self
    }
}

fn unavailable() -> String {
    format!(
        "{}: the embedded browser is Windows-only",
        super::HOST_UNAVAILABLE
    )
}

pub fn is_live(_host: &Arc<Shared>) -> bool {
    false
}

pub fn active_tab_id(_host: &Arc<Shared>) -> Option<String> {
    None
}

pub fn active_child_handle(_host: &Arc<Shared>) -> Option<isize> {
    None
}

pub fn ensure(
    _host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    _profile: PathBuf,
) -> Result<(), String> {
    Err(unavailable())
}

pub fn create_tab(
    _host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    _url: Option<&str>,
) -> Result<TabInfo, String> {
    Err(unavailable())
}

pub fn switch_tab(
    _host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    _id: &str,
) -> Result<TabInfo, String> {
    Err(unavailable())
}

pub fn close_tab(
    _host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    _id: &str,
) -> Result<Vec<TabInfo>, String> {
    Err(unavailable())
}

pub fn list_tabs(_host: &Arc<Shared>, _app: &tauri::AppHandle) -> Vec<TabInfo> {
    Vec::new()
}

pub fn set_region(
    _host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    _rect: CssRect,
    _scale: f64,
) -> Result<RegionPlan, String> {
    Err(unavailable())
}

pub fn set_visible(
    _host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    _visible: bool,
) -> Result<(), String> {
    Err(unavailable())
}

pub fn set_surface(
    _host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    _rect: CssRect,
    _scale: f64,
    _visible: bool,
) -> Result<SurfacePlacement, String> {
    Err(unavailable())
}

pub fn cdp(
    _host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    _tab: Option<&str>,
    _method: &str,
    _params: &str,
) -> Result<String, String> {
    Err(unavailable())
}

pub fn navigate(
    _host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    _tab: Option<&str>,
    _url: &str,
) -> Result<(), String> {
    Err(unavailable())
}

pub fn session_info(_host: &Arc<Shared>, _app: &tauri::AppHandle) -> HostSessionInfo {
    HostSessionInfo {
        live: false,
        child_handle: None,
        profile_dir: None,
        bounds: PhysicalRect::default(),
        visible: false,
        url: None,
        title: None,
        session_generation: 0,
        view_seq: 0,
        tabs: Vec::new(),
        active_tab_id: None,
        readiness: BrowserReadiness::Closed,
        waiting_for_user: false,
    }
}

pub fn session_info_cached(host: &Arc<Shared>, app: &tauri::AppHandle) -> HostSessionInfo {
    session_info(host, app)
}

pub fn downloads_snapshot(_host: &Arc<Shared>) -> Vec<DownloadRecord> {
    Vec::new()
}

pub fn waiting_for_user(_host: &Arc<Shared>) -> bool {
    false
}

pub fn tab_url(_host: &Arc<Shared>, _tab: &str) -> Option<String> {
    None
}

pub fn tab_title(_host: &Arc<Shared>, _tab: &str) -> Option<String> {
    None
}

pub fn note_agent_action(_host: &Arc<Shared>) {}

pub fn human_seq(_host: &Arc<Shared>) -> u64 {
    0
}

pub fn destroy(_host: &Arc<Shared>, _app: &tauri::AppHandle) -> Result<(), String> {
    Ok(())
}
}
