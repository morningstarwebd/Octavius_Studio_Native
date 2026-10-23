#![allow(non_snake_case)]

use super::*;
use std::ffi::c_void;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::browser::cdp_client::CdpClient;
use crate::browser::dispatch::{Cancellation, Priority};
use crate::browser::events::DownloadState;
use crate::browser::host::{
    self, BrowserReadiness, CdpPurpose, DownloadRecord, HostSessionInfo, SurfacePlacement, TabInfo,
    TabState, CssRectWire,
};
use crate::browser::interaction::{Attribution, InputSignal, InteractionMonitor};
use crate::browser::region::{self, CssRect, GeometryProof, PhysicalRect, RegionPlan};


pub(crate) fn apply_event(host: &Arc<Shared>, event: &serde_json::Value) {
    let Some(method) = event.get("method").and_then(|v| v.as_str()) else {
        return;
    };
    match method {
        "Target.attachedToTarget" => {
            // Auto-attach flattens every child target into a sessionId; keep the
            // inverted index so downloads can be attributed to their tab.
            if let Some(p) = event.get("params") {
                if let (Some(sid), Some(ti)) = (
                    p.get("sessionId").and_then(|v| v.as_str()),
                    p.get("targetInfo")
                        .and_then(|v| v.get("targetId"))
                        .and_then(|v| v.as_str()),
                ) {
                    host.frame_to_tab
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(sid.to_string(), ti.to_string());
                }
            }
        }
        "Target.detachedFromTarget" => {
            if let Some(sid) = event
                .get("params")
                .and_then(|p| p.get("sessionId"))
                .and_then(|v| v.as_str())
            {
                host.frame_to_tab
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(sid);
            }
        }
        "Target.targetCreated" => {
            // A tab created by a human pressing Ctrl+T arrives here, not on
            // targetInfoChanged; without this arm the human's new tab is
            // invisible to Agent X. Deliberately NOT made active: Chromium
            // opens new tabs as foreground, but the active flag is decided by
            // Page events — inferring it here makes the active tab flicker.
            if let Some(info) = event.get("params").and_then(|p| p.get("targetInfo")) {
                let kind = info.get("type").and_then(|v| v.as_str()).unwrap_or("");
                let id = info.get("targetId").and_then(|v| v.as_str());
                if kind == "page" {
                    if let Some(id) = id {
                        let mut inner = host.lock();
                        if !inner.tabs.iter().any(|t| t.id == id) {
                            let seq = host.next_tab_seq();
                            let title =
                                non_empty(info.get("title").and_then(|v| v.as_str()).unwrap_or(""));
                            inner.tabs.push(TabInfo {
                                id: id.to_string(),
                                title: title.clone(),
                                url: non_empty(info.get("url").and_then(|v| v.as_str()).unwrap_or("")),
                                created_seq: seq,
                                display_title: title.unwrap_or_else(|| "New Tab".to_string()),
                                state: TabState::Loading,
                                navigation_seq: 0,
                                title_seq: 0,
                            });
                        }
                    }
                }
            }
        }
        "Target.targetInfoChanged" => {
            if let Some(info) = event.get("params").and_then(|p| p.get("targetInfo")) {
                let id = info.get("targetId").and_then(|v| v.as_str());
                let url = info.get("url").and_then(|v| v.as_str());
                let title = info.get("title").and_then(|v| v.as_str());
                if let Some(id) = id {
                    let mut inner = host.lock();
                    if let Some(tab) = inner.tabs.iter_mut().find(|t| t.id == id) {
                        if let Some(url) = url {
                            tab.url = Some(url.to_string());
                        }
                        if let Some(title) = title {
                            tab.title = Some(title.to_string());
                            tab.display_title = title.to_string();
                        }
                    }
                }
            }
        }
        "Target.targetDestroyed" => {
            if let Some(id) = event
                .get("params")
                .and_then(|p| p.get("targetId"))
                .and_then(|v| v.as_str())
            {
                let mut inner = host.lock();
                inner.tabs.retain(|t| t.id != id);
                if inner.active_tab_id.as_deref() == Some(id) {
                    inner.active_tab_id = inner.tabs.first().map(|t| t.id.clone());
                }
            }
        }
        "Target.targetActivated" => {
            // Human Ctrl+Tab (or clicking the Chromium tab strip) changes the
            // foreground target without any Octavius command. Without this arm
            // active_tab_id desyncs and Agent X acts on the wrong tab.
            if let Some(id) = event
                .get("params")
                .and_then(|p| p.get("targetId"))
                .and_then(|v| v.as_str())
            {
                let mut inner = host.lock();
                if inner.tabs.iter().any(|t| t.id == id) {
                    inner.active_tab_id = Some(id.to_string());
                }
            }
        }
        "Browser.downloadWillBegin" => {
            if let Some(params) = event.get("params") {
                // Attribute the download to the tab that started it. The event
                // carries a frameId (when Page.enable is on) or a targetId; the
                // inverted index from Target.attachedToTarget maps it to the
                // tab. A download whose origin cannot be proven is refused —
                // an empty tab_id downstream is how tabs got lost (§23).
                let frame_or_target = params
                    .get("frameId")
                    .and_then(|v| v.as_str())
                    .or_else(|| params.get("targetId").and_then(|v| v.as_str()))
                    .unwrap_or("");
                let tab_id = if frame_or_target.is_empty() {
                    String::new()
                } else {
                    host.frame_to_tab
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get(frame_or_target)
                        .cloned()
                        .unwrap_or_default()
                };
                if tab_id.is_empty() {
                    crate::ai::trace::ai_trace(
                        "download",
                        "no frameId->tab mapping; refusing to record",
                    );
                    return;
                }
                let mut downloads = host.downloads.lock().unwrap_or_else(|e| e.into_inner());
                downloads.push(DownloadRecord {
                    id: params
                        .get("guid")
                        .and_then(|v| v.as_str())
                        .or_else(|| params.get("downloadId").and_then(|v| v.as_str()))
                        .unwrap_or("")
                        .to_string(),
                    tab_id,
                    url: params
                        .get("url")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    filename: params
                        .get("suggestedFilename")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    path: None,
                    state: DownloadState::InProgress,
                    bytes_received: 0,
                    total_bytes: params
                        .get("totalBytes")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0),
                    error: None,
                });
            }
        }
        "Browser.downloadProgress" => {
            if let Some(params) = event.get("params") {
                let id = params
                    .get("guid")
                    .and_then(|v| v.as_str())
                    .or_else(|| params.get("downloadId").and_then(|v| v.as_str()))
                    .unwrap_or("")
                    .to_string();
                let mut downloads = host.downloads.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(record) = downloads.iter_mut().find(|d| d.id == id) {
                    record.bytes_received = params
                        .get("receivedBytes")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(record.bytes_received);
                    record.total_bytes = params
                        .get("totalBytes")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(record.total_bytes);
                    record.path = params
                        .get("path")
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                        .or_else(|| record.path.clone());
                    record.state = match params
                        .get("state")
                        .and_then(|v| v.as_str())
                        .unwrap_or("inProgress")
                    {
                        "completed" => DownloadState::Completed,
                        "canceled" | "interrupted" => DownloadState::Interrupted,
                        _ => DownloadState::InProgress,
                    };
                }
            }
        }
        "Fetch.authRequired" => {
            let origin = event
                .get("params")
                .and_then(|p| p.get("request"))
                .and_then(|r| r.get("url"))
                .and_then(|u| u.as_str())
                .map(origin_of)
                .unwrap_or_default();
            let mut pending = host.pending_auth.lock().unwrap_or_else(|e| e.into_inner());
            *pending = Some((
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0),
                origin,
            ));
        }
        "Network.responseReceived" => {
            if let Some(params) = event.get("params") {
                let status = params
                    .get("response")
                    .and_then(|r| r.get("status"))
                    .and_then(|s| s.as_i64());
                if status == Some(401) || status == Some(407) {
                    let origin = params
                        .get("response")
                        .and_then(|r| r.get("url"))
                        .and_then(|u| u.as_str())
                        .map(origin_of)
                        .unwrap_or_default();
                    let mut pending = host.pending_auth.lock().unwrap_or_else(|e| e.into_inner());
                    *pending = Some((
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(0),
                        origin,
                    ));
                }
            }
        }
        "Page.frameNavigated" => {
            let mut pending = host.pending_auth.lock().unwrap_or_else(|e| e.into_inner());
            *pending = None;
        }
        _ => {}
    }
}

pub(crate) fn origin_of(url: &str) -> String {
    if let Some((scheme, rest)) = url.split_once("://") {
        if let Some(host_part) = rest.split('/').next() {
            return format!("{scheme}://{host_part}");
        }
    }
    url.to_string()
}

/// Self-binding trusted-input marker probe. It installs the listeners on
/// first call and then atomically consumes the pending flag.
pub(crate) const HUMAN_MARKER_PROBE: &str = r#"(function(){try{if(!window.__octaviusUserInputBound){window.__octaviusUserInputBound=true;window.__octaviusUserInput=false;document.addEventListener("pointerdown",function(e){if(e.isTrusted)window.__octaviusUserInput=true;},true);document.addEventListener("keydown",function(e){if(e.isTrusted)window.__octaviusUserInput=true;},true);}return window.__octaviusUserInput?(window.__octaviusUserInput=false,true):false;}catch(e){return false;}})()"#;

/// Read and consume the page's trusted-input marker. Returns `true` when the
/// poll was suppressed because the agent is mid-action.
pub(crate) fn poll_human_marker(host: &Arc<Shared>) -> bool {
    if let Some(last) = *host
        .last_agent_action
        .lock()
        .unwrap_or_else(|e| e.into_inner())
    {
        let window = Duration::from_millis(host.agent_window_ms.load(Ordering::SeqCst));
        if Instant::now() < last + window {
            return true;
        }
    }
    let Some(client) = host.cdp_client() else {
        return false;
    };
    let tab_id = host.lock().active_tab_id.clone();
    let params = serde_json::json!({"expression": HUMAN_MARKER_PROBE, "returnByValue": true})
        .to_string();
    if let Ok(raw) = client.call(
        tab_id.as_deref(),
        "Runtime.evaluate",
        &params,
        Duration::from_millis(2000),
    ) {
        if raw.contains("\"value\":true") {
            host.human_seq.fetch_add(1, Ordering::SeqCst);
        }
    }
    false
}

pub(crate) fn pump_events(host: Arc<Shared>) {
    loop {
        {
            let events = host
                .browser_events
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let Some(events) = events.as_ref() else {
                // The channel was reset by destroy(): this pump's session is
                // over. The next ensure() spawns a fresh pump on a fresh
                // channel.
                return;
            };
            loop {
                match events.try_recv() {
                    Ok(event) => apply_event(&host, &event),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            }
        }
        if host.is_live_internal() {
            let _suppressed = poll_human_marker(&host);
        }
        if host
            .destroyed
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

// ---------------------------------------------------------------------------
// Public free functions (mirror the old CEF contract)
// ---------------------------------------------------------------------------



pub fn note_agent_action(host: &Arc<Shared>) {
    host.agent_seq.fetch_add(1, Ordering::SeqCst);
    *host
        .last_agent_action
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    // Arm the interaction monitor's suppression window too: the native input
    // observer classifies through the same monitor, and the agent's own
    // synthetic clicks must never be read as a human takeover there either.
    host.interaction
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .note_agent_action(Instant::now());
}

pub fn human_seq(host: &Arc<Shared>) -> u64 {
    host.human_seq.load(Ordering::SeqCst)
}

/// Feed one classified native input signal into the host's interaction
/// monitor. A deliberate signal outside the agent's suppression window is
/// promoted exactly like the page-level marker, and the promotion bumps
/// `human_seq` — which is what the runtime's ownership transition reads.
/// Incidental signals (scroll, pointer motion) are recorded but never
/// promote on their own.
pub fn observe_native_input(host: &Arc<Shared>, signal: InputSignal) {
    let now = Instant::now();
    let promotion = host
        .interaction
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .observe(signal, now);
    if matches!(promotion, Attribution::Human) {
        host.human_seq.fetch_add(1, Ordering::SeqCst);
        crate::ai::trace::ai_trace(
            "browser-ownership",
            "native input promoted to human takeover",
        );
        let launch_id = host
            .last_launch_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_else(|| "b-000000-ownership".to_string());
        super::diag::emit_agent(
            "INFO",
            "agent-ownership-changed",
            &format!("launch_id={launch_id}"),
            format!(
                "owner=user reason=native-deliberate human_seq={} signal={signal:?}",
                host.human_seq.load(Ordering::SeqCst)
            ),
        );
    }
}

pub fn configure_input(agent_window_ms: i32) {
    let _ = agent_window_ms;
}



pub fn cancel(host: &Arc<Shared>) {
    host.cancel.cancel();
}

pub fn reset_cancel(host: &Arc<Shared>) {
    host.cancel.reset();
}

pub fn is_cancelled(host: &Arc<Shared>) -> bool {
    host.cancel.is_cancelled()
}

pub fn cancellation(host: &Arc<Shared>) -> Cancellation {
    host.cancel.clone()
}



pub fn perceive_slot(host: &Arc<Shared>, tab: Option<&str>) -> super::dispatch::PerceiveSlotGuard {
    let name = tab
        .map(str::to_string)
        .or_else(|| active_tab_id(host))
        .unwrap_or_default();
    host.perceiving.acquire(&name)
}

pub fn admission_floor(host: &Arc<Shared>, priority: Priority) -> host::OriginFloorGuard {
    let previous = host
        .origin_floor
        .swap(priority.as_rank(), std::sync::atomic::Ordering::SeqCst);
    host::OriginFloorGuard {
        host: Arc::clone(host),
        previous,
    }
}

pub fn perception_in_flight(host: &Arc<Shared>, tab: Option<&str>) -> bool {
    let name = tab
        .map(str::to_string)
        .or_else(|| active_tab_id(host))
        .unwrap_or_default();
    host.perceiving.is_busy(&name)
}
