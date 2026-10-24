#![allow(non_snake_case)]

use super::*;
use crate::browser::cdp_client::TargetInfo;
use crate::browser::host::{self, TabInfo};
use std::path::PathBuf;

use super::*;

fn target(id: &str, kind: &str, url: &str, title: &str) -> TargetInfo {
    TargetInfo {
        id: id.to_string(),
        kind: kind.to_string(),
        url: url.to_string(),
        title: title.to_string(),
        websocket_url: String::new(),
    }
}

fn tab(id: &str, created_seq: u64) -> TabInfo {
    TabInfo {
        id: id.to_string(),
        title: None,
        url: None,
        created_seq,
        display_title: "New Tab".to_string(),
        state: TabState::New,
        navigation_seq: 0,
        title_seq: 0,
    }
}

#[test]
fn only_page_targets_become_tabs() {
    // The browser also reports workers and other targets. A worker is not
    // something a person can switch to, so projecting it would invent tabs
    // the user cannot see or close.
    let tabs = project_tabs(
        &[],
        &[
            target("t1", "page", "https://duckduckgo.com/", "DuckDuckGo"),
            target("w1", "service_worker", "https://x/sw.js", ""),
            target("b1", "browser", "", ""),
        ],
    );
    assert_eq!(tabs.len(), 1);
    assert_eq!(tabs[0].id, "t1");
    assert_eq!(tabs[0].title.as_deref(), Some("DuckDuckGo"));
    assert_eq!(tabs[0].display_title, "DuckDuckGo");
}

#[test]
fn a_tab_that_has_not_navigated_yet_is_unknown_not_blank() {
    // `about:blank` is a real URL and an empty title is real too, but a
    // strip that renders `about:blank` and `""` looks broken. `None` is the
    // honest answer and the label falls back to "New Tab".
    let tabs = project_tabs(
        &[],
        &[target("t1", "page", "about:blank", "")],
    );
    assert_eq!(tabs[0].title, None);
    assert_eq!(tabs[0].url, None);
    assert_eq!(tabs[0].display_title, "New Tab");
}

#[test]
fn the_creation_ordinal_survives_a_refresh() {
    // The ordinal is what keeps the strip stable while the browser
    // reorders or renames tabs. Recomputing it from list position would
    // renumber every tab on every snapshot.
    let previous = vec![tab("t1", 1), tab("t2", 2)];
    let tabs = project_tabs(
        &previous,
        &[
            target("t2", "page", "https://b.example/", "B"),
            target("t1", "page", "https://a.example/", "A"),
            target("t3", "page", "https://c.example/", "C"),
        ],
    );
    let seq = |id: &str| tabs.iter().find(|t| t.id == id).unwrap().created_seq;
    assert_eq!(seq("t1"), 1);
    assert_eq!(seq("t2"), 2);
    // A tab the browser created behind our back has no ordinal yet; the
    // host assigns the next one rather than pretending it was first.
    assert_eq!(seq("t3"), 3);
}

#[test]
fn a_closed_tab_disappears_because_the_browser_said_so() {
    // React is not the source of truth. If the browser closed a tab, the
    // projection must not resurrect it from cached state.
    let previous = vec![tab("t1", 1), tab("t2", 2)];
    let tabs = project_tabs(&previous, &[target("t1", "page", "https://a/", "A")]);
    assert_eq!(tabs.len(), 1);
    assert_eq!(tabs[0].id, "t1");
}

#[test]
fn an_auth_wall_is_detected_from_the_browser_not_from_a_button() {
    let host = Arc::new(Shared::new());
    assert!(!waiting_for_user(&host));
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Network.responseReceived",
            "params": {
                "response": {"status": 401, "url": "https://example.com/login"}
            }
        }),
    );
    assert!(waiting_for_user(&host));
    // A navigation after the wall means it was answered, one way or another.
    apply_event(&host, &serde_json::json!({"method": "Page.frameNavigated", "params": {}}));
    assert!(!waiting_for_user(&host));
}

#[test]
fn an_agent_action_suppresses_the_human_signal() {
    // The direction that matters: the agent's own synthetic input must
    // never be read as a person taking the browser.
    let host = Arc::new(Shared::new());
    note_agent_action(&host);
    // The poll reports `true` (suppressed) while the agent window is open:
    // nothing inside it may be consumed as a human signal, and the
    // human_seq must not have moved.
    let blocked = poll_human_marker(&host);
    assert!(blocked, "the poll is suppressed inside the agent window");
    assert_eq!(human_seq(&host), 0, "no marker may be consumed inside the agent window");
}

#[test]
fn a_download_keeps_its_identity_across_both_events() {
    let host = Arc::new(Shared::new());
    // The runtime learns frame->tab from auto-attach; without a provable
    // origin the download is refused, so the test seeds the same mapping
    // a live session would have.
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Target.attachedToTarget",
            "params": {"sessionId": "s-1", "targetInfo": {"targetId": "t-1"}}
        }),
    );
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Browser.downloadWillBegin",
            "params": {
                "guid": "dl-1",
                "frameId": "s-1",
                "url": "https://x/a.mp4",
                "suggestedFilename": "a.mp4",
                "totalBytes": 100
            }
        }),
    );
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Browser.downloadProgress",
            "params": {"guid": "dl-1", "state": "completed", "receivedBytes": 100, "path": "C:\\tmp\\a.mp4"}
        }),
    );
    let records = downloads_snapshot(&host);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].id, "dl-1");
    assert_eq!(records[0].filename, "a.mp4");
    assert_eq!(records[0].bytes_received, 100);
    assert!(matches!(records[0].state, DownloadState::Completed));
    assert_eq!(records[0].tab_id, "t-1", "download carries its tab");
    assert_eq!(records[0].path.as_deref(), Some("C:\\tmp\\a.mp4"));
}

#[test]
fn auth_prompt_returns_pending_origin() {
    // §B.6: the prompt must be readable from the host's own state, not
    // answered with a constant `None`.
    let host = Arc::new(Shared::new());
    assert_eq!(auth_prompt(&host), None);
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Network.responseReceived",
            "params": {
                "response": {"status": 401, "url": "https://example.com/login"}
            }
        }),
    );
    assert_eq!(auth_prompt(&host), Some("https://example.com".to_string()));
    apply_event(
        &host,
        &serde_json::json!({"method": "Page.frameNavigated", "params": {}}),
    );
    assert_eq!(auth_prompt(&host), None);
}

#[test]
fn download_carries_origin_tab_id() {
    // §B.7: a download must name the tab that started it. Without the
    // frame->tab mapping the record used to carry an empty tab_id.
    let host = Arc::new(Shared::new());
    host.frame_to_tab
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert("frame-A".to_string(), "tab-1".to_string());
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Browser.downloadWillBegin",
            "params": {
                "guid": "dl-1",
                "frameId": "frame-A",
                "url": "https://x/a.mp4",
                "suggestedFilename": "a.mp4"
            }
        }),
    );
    let records = downloads_snapshot(&host);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].tab_id, "tab-1");
}

#[test]
fn a_download_with_no_proven_origin_is_refused() {
    // An unmapped download is not recorded with a blank tab_id; it is
    // refused, because a blank owner is how tabs got lost.
    let host = Arc::new(Shared::new());
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Browser.downloadWillBegin",
            "params": {"guid": "dl-9", "frameId": "unknown-frame"}
        }),
    );
    assert!(downloads_snapshot(&host).is_empty());
}

#[test]
fn target_created_adds_a_tab() {
    // §B.8: Ctrl+T arrives on Target.targetCreated, which used to be
    // unhandled, so a human's new tab was invisible to Agent X.
    let host = Arc::new(Shared::new());
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Target.targetCreated",
            "params": {
                "targetInfo": {
                    "targetId": "t9",
                    "type": "page",
                    "title": "New Tab",
                    "url": "about:blank"
                }
            }
        }),
    );
    let inner = host.lock();
    assert_eq!(inner.tabs.len(), 1);
    assert_eq!(inner.tabs[0].id, "t9");
    // Deliberately not made active: the flag is decided by Page events.
    assert_eq!(inner.active_tab_id, None);
}

#[test]
fn target_created_event_for_a_worker_is_ignored() {
    let host = Arc::new(Shared::new());
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Target.targetCreated",
            "params": {
                "targetInfo": {
                    "targetId": "w1",
                    "type": "service_worker",
                    "url": "https://x/sw.js"
                }
            }
        }),
    );
    assert!(host.lock().tabs.is_empty());
}

#[test]
fn detached_from_target_drops_its_frame_mapping() {
    let host = Arc::new(Shared::new());
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Target.attachedToTarget",
            "params": {"sessionId": "s1", "targetInfo": {"targetId": "tab-1"}}
        }),
    );
    assert!(host
        .frame_to_tab
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains_key("s1"));
    apply_event(
        &host,
        &serde_json::json!({
            "method": "Target.detachedFromTarget",
            "params": {"sessionId": "s1"}
        }),
    );
    assert!(!host
        .frame_to_tab
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains_key("s1"));
}

#[test]
fn native_input_promotes_on_lbuttondown() {
    // §C.2: a deliberate native signal (click on the browser's own chrome)
    // outside the agent window bumps human_seq, which is what the runtime
    // reads to hand the tab to the human.
    let host = Arc::new(Shared::new());
    assert_eq!(human_seq(&host), 0);
    observe_native_input(&host, InputSignal::Deliberate);
    assert_eq!(human_seq(&host), 1);
}

#[test]
fn a_lone_native_scroll_never_promotes() {
    let host = Arc::new(Shared::new());
    for _ in 0..50 {
        observe_native_input(&host, InputSignal::Incidental);
    }
    assert_eq!(human_seq(&host), 0);
}

#[test]
fn an_agent_action_suppresses_the_native_signal_too() {
    let host = Arc::new(Shared::new());
    note_agent_action(&host);
    observe_native_input(&host, InputSignal::Deliberate);
    assert_eq!(human_seq(&host), 0, "the agent's own click is not a takeover");
}

#[test]
fn browser_exe_path_prefers_the_pinned_layout() {
    // §A.3: resolution is override -> packaged -> single dev path -> fail.
    // With no env override in the test process, the answer must be the one
    // pinned repo location when it exists, and the failure message must
    // name both remedies when it does not.
    let resolved = browser_exe_path();
    match resolved {
        Ok(path) => {
            let text = path.to_string_lossy().replace('\\', "/");
            assert!(
                text.ends_with("browser-runtime/chrome.exe"),
                "unexpected runtime path: {text}"
            );
        }
        Err(message) => {
            assert!(message.contains(host::HOST_ENV_FAILED));
            assert!(message.contains("OCTAVIUS_BROWSER_EXE"));
        }
    }
}

/// WMI-brokered launch needs `-EncodedCommand` base64 with zero
    /// third-party help; pin the hand-rolled encoder against known vectors
/// (a wrong alphabet silently launches garbage).
#[cfg(windows)]
#[test]
fn base64_encoder_matches_rfc4648_vectors() {
    assert_eq!(base64_encode(b""), "");
    assert_eq!(base64_encode(b"f"), "Zg==");
    assert_eq!(base64_encode(b"fo"), "Zm8=");
    assert_eq!(base64_encode(b"foo"), "Zm9v");
    assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
    assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
    assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
}

#[test]
fn flattened_runtime_copy_is_rejected_before_launch() {
    // Oct 2026: the deployed copy had chrome.exe but its locale tree was
    // flattened (top-level paks, empty locales/) and Chromium 0x80000003'd
    // before any window/CDP/log. Resolution must refuse such a copy and
    // name the missing files instead of launching a doomed process.
    let dir = std::env::temp_dir().join("octavius-runtime-complete-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("locales")).unwrap();
    let exe = dir.join("chrome.exe");
    std::fs::write(&exe, b"fake").unwrap();
    // chrome.exe alone is NOT enough.
    assert!(!runtime_dir_is_complete(&exe));
    assert!(missing_runtime_files(&exe).contains(&"locales/en-US.pak".to_string()));
    for f in ["chrome.dll", "resources.pak", "icudtl.dat"] {
        std::fs::write(dir.join(f), b"fake").unwrap();
    }
    // DLLs alone are still NOT enough without the locale tree.
    assert!(!runtime_dir_is_complete(&exe));
    std::fs::write(dir.join("locales").join("en-US.pak"), b"fake").unwrap();
    assert!(runtime_dir_is_complete(&exe));
    assert!(missing_runtime_files(&exe).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Live spawn race test (opt-in): proves the production spawn recipe
/// (`spawn_browser_process`: fresh hidden console, no inheritance) reaches CDP.
/// Regression guard for BROWSER_CDP_PORT_FAILED/exit 0x80000003, which was
/// caused first by an incomplete dev resource copy (missing locales/) and
/// would recur with NUL/pipe/file/redirected stdio or CREATE_NO_WINDOW.
/// Run: `$env:OCTAVIUS_LIVE_SPAWN_TEST=1; cargo test --lib live_spawn`
#[test]
fn live_spawn_reaches_cdp_with_nul_stdio() {
    if std::env::var("OCTAVIUS_LIVE_SPAWN_TEST").is_err() {
        return;
    }
    let exe = match browser_exe_path() {
        Ok(p) => p,
        Err(e) => panic!("no runtime: {e}"),
    };
    let profile = std::env::temp_dir().join("octavius-live-spawn-test");
    let _ = std::fs::create_dir_all(&profile);
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let mut child = spawn_browser_process(&exe, &profile, port).expect("spawn");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let mut ok = false;
    while std::time::Instant::now() < deadline {
        if CdpClient::probe(port) {
            ok = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    let exit = child.try_wait().ok().flatten().map(|s| s.code());
    let _ = child.kill();
    let _ = child.wait();
    assert!(ok, "CDP never opened (exit={exit:?}) — spawn recipe regressed");
}
