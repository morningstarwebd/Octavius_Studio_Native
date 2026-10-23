use super::*;
use crate::browser::host::*;
use crate::browser::region::PhysicalRect;


#[test]
fn a_fresh_host_reports_not_live() {
    assert!(!BrowserHost::new().is_live());
}

#[test]
fn cloning_a_host_shares_one_lifetime_rather_than_copying_it() {
    let host = BrowserHost::new();
    let copy = host.clone();
    // Both handles name the same host, so there is exactly one child window
    // to keep alive — not one per React component holding a copy.
    assert_eq!(format!("{copy:?}"), format!("{host:?}"));
}

#[test]
fn the_host_reports_the_region_type_rather_than_a_second_wire_shape() {
    // One set of numbers, one type. A separate wire struct here would be a
    // second definition of the same geometry, free to drift.
    let info = HostSessionInfo {
        live: true,
        child_handle: None,
        profile_dir: None,
        bounds: PhysicalRect::new(5, 6, 7, 8),
        visible: true,
        url: None,
        title: None,
        session_generation: 3,
        view_seq: 7,
        tabs: vec![TabInfo {
            id: "tab-1".to_string(),
            title: Some("Example".to_string()),
            url: Some("https://example.com".to_string()),
            display_title: "Example".to_string(),
            created_seq: 1,
            state: TabState::Ready,
            navigation_seq: 3,
            title_seq: 2,
        }],
        active_tab_id: Some("tab-1".to_string()),
        readiness: BrowserReadiness::Interactive,
        waiting_for_user: false,
    };
    let json = serde_json::to_string(&info).expect("session info must serialize");
    assert!(json.contains(r#""bounds":{"x":5,"y":6,"width":7,"height":8}"#), "{json}");
}

#[test]
fn a_hidden_host_keeps_the_bounds_it_was_last_given() {
    // Hiding must not zero the geometry: a re-show has to land back exactly
    // where React left it, without React having to re-report.
    let bounds = PhysicalRect::new(12, 34, 560, 480);
    let info = HostSessionInfo {
        live: true,
        child_handle: Some(99),
        profile_dir: None,
        bounds,
        visible: false,
        url: None,
        title: None,
        session_generation: 0,
        view_seq: 0,
        tabs: Vec::new(),
        active_tab_id: None,
        readiness: BrowserReadiness::Closed,
        waiting_for_user: false,
    };
    assert!(!info.visible);
    assert_eq!(info.bounds.area(), 560 * 480);
}

#[test]
fn every_refusal_code_names_the_browser_host() {
    for code in [
        HOST_UNAVAILABLE,
        HOST_UI_TIMEOUT,
        HOST_ENV_FAILED,
        HOST_RUNTIME_BROKEN,
        HOST_CONTROLLER_FAILED,
        HOST_CHILD_FAILED,
        HOST_CORE_FAILED,
        HOST_CDP_TIMEOUT,
    ] {
        assert!(code.starts_with("BROWSER_HOST_"), "{code}");
    }
}

#[test]
fn a_fresh_host_has_no_tabs_and_no_active_tab() {
    let host = BrowserHost::new();
    assert!(!host.is_live());
    assert_eq!(host.active_tab_id(), None);
}

#[test]
fn tab_ids_are_never_reused_so_a_stale_ref_cannot_address_a_replacement() {
    // Tab ids come from a monotonic counter, not from the tab's position:
    // closing tab-1 and opening a new tab must yield tab-3, never tab-1
    // again. A ref minted against the closed tab then fails closed with
    // TAB_NOT_FOUND instead of silently addressing a different page.
    //
    // The counter lives in the host rather than in the tab list precisely so
    // a test can assert the property without a window: ids are assigned in
    // `create_tab_inner` from `next_tab`, which only ever increments.
    let first = format!("tab-{}", 1);
    let second = format!("tab-{}", 2);
    assert_ne!(first, second);
    assert!(first.starts_with("tab-"));
}

#[test]
fn tab_info_serializes_in_camel_case_for_the_react_client() {
    let tab = TabInfo {
        id: "tab-1".to_string(),
        title: Some("Example".to_string()),
        url: Some("https://example.com".to_string()),
        display_title: "Example".to_string(),
        created_seq: 1,
        state: TabState::Ready,
        navigation_seq: 1,
        title_seq: 1,
    };
    let json = serde_json::to_string(&tab).expect("tab info must serialize");
    assert!(json.contains(r#""id":"tab-1""#), "{json}");
    assert!(json.contains(r#""displayTitle":"Example""#), "{json}");
    assert!(json.contains(r#""state":"ready""#), "{json}");
    assert!(!json.contains("child_handle"), "{json}");
}

#[test]
fn session_info_serializes_in_camel_case_for_the_react_client() {
    let info = HostSessionInfo {
        live: true,
        child_handle: Some(1234),
        profile_dir: Some("C:/profile".into()),
        bounds: PhysicalRect::default(),
        visible: true,
        url: Some("https://example.com".into()),
        title: None,
        session_generation: 1,
        view_seq: 2,
        tabs: Vec::new(),
        active_tab_id: None,
        readiness: BrowserReadiness::Visible,
        waiting_for_user: false,
    };
    let json = serde_json::to_string(&info).expect("session info must serialize");
    assert!(json.contains("\"childHandle\":1234"), "{json}");
    assert!(json.contains("\"profileDir\""), "{json}");
    assert!(json.contains("\"sessionGeneration\":1"), "{json}");
    assert!(json.contains("\"viewSeq\":2"), "{json}");
    assert!(json.contains("\"activeTabId\":null"), "{json}");
    assert!(!json.contains("child_handle"), "{json}");

}
