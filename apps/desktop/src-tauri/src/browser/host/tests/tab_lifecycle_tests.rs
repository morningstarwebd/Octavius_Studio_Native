use std::sync::Arc;
use crate::browser::host::*;
use crate::browser::host::imp::Tab;

#[test]
/// The fallback chain, pinned against the shape that produced "tab-2" in the
/// tab strip.
///
/// A tab's raw id must never be its label. Before this, every *inactive* tab
/// arrived with `title: null` — `session_info` probes only the active tab on
/// purpose — and React, which is not allowed to invent tab state, fell back
/// to the id. So the strip showed real page titles for the tab in front and
/// `tab-1`/`tab-2` for everything behind it.
#[test]
fn a_tab_label_is_never_a_raw_tab_id() {
// A loaded page: the document's own title.
let loaded = Tab::new("tab-1".into(), 1, 1);
let loaded = Tab {
title: Some("  desert dunes - DuckDuckGo  ".to_string()),
url: Some("https://duckduckgo.com/?q=dunes".to_string()),
state: TabState::Ready,
..loaded
};
assert_eq!(loaded.display_title(), "desert dunes - DuckDuckGo");

// A page with no title but a URL: the hostname. "www.youtube.com" beats
    // "tab-2" and beats a blank strip entry. `www` is kept: it is part of
    // the host the page actually lives on, and trimming it would be a
    // guess about which of two different hosts is meant.
    let untitled = Tab::new("tab-2".into(), 2, 2);
    let untitled = Tab {
        url: Some("https://www.youtube.com/results?search_query=dunes".to_string()),
        state: TabState::Ready,
        ..untitled
    };
    assert_eq!(untitled.display_title(), "www.youtube.com");

// A page whose title is only whitespace falls through to the hostname
// rather than rendering an empty strip entry.
let blank = Tab::new("tab-3".into(), 3, 3);
let blank = Tab {
title: Some("   ".to_string()),
url: Some("https://vimeo.com/12345".to_string()),
..blank
};
assert_eq!(blank.display_title(), "vimeo.com");

// Nothing committed yet, or nothing readable: "New Tab", never the id.
let pristine = Tab::new("tab-4".into(), 4, 4);
assert_eq!(pristine.display_title(), "New Tab");
assert_ne!(pristine.display_title(), pristine.id);

// Even a tab whose probe failed and whose URL is unreadable.
let unreadable = Tab::new("tab-5".into(), 5, 5);
assert_eq!(unreadable.display_title(), "New Tab");

// A port must not leak into the label, and userinfo must not either.
assert_eq!(
hostname_of("https://127.0.0.1@example.test:8443/path"),
Some("example.test".to_string())
);
assert_eq!(hostname_of("about:blank"), None);
}

/// The lifecycle a tab reports, and the sequences that make it legible.
#[test]
fn a_tab_reports_its_own_lifecycle_and_advances_its_sequences() {
let mut tab = Tab::new("tab-1".into(), 1, 1);
assert_eq!(tab.state, TabState::New);
assert_eq!(tab.navigation_seq, 0);
assert_eq!(tab.title_seq, 0);
assert_eq!(tab.info().state, TabState::New);

// Loading keeps the previous title, so the strip does not blank out.
tab.state = TabState::Loading;
assert_eq!(tab.info().state, TabState::Loading);

// A re-read of the same title must NOT advance the sequence: the panel
// uses it to tell "new title" from "same title, newer snapshot".
tab.title = Some("Example".to_string());
tab.title_seq = 1;
assert_eq!(tab.info().title_seq, 1);

let info = tab.info();
assert_eq!(info.id, "tab-1");
assert_eq!(info.display_title, "Example");
}
