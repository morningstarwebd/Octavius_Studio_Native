//! Regression: natively imported media must be loadable by the webview.
//!
//! New imports are stored under `<app_data>/<identifier>/projects/<id>/assets/`
//! and surfaced to `<video>`/`<audio>`/`fetch()` as Tauri asset-protocol URLs
//! (`http://asset.localhost/…`). Two shell-config layers each independently
//! decide whether those URLs load:
//!
//! 1. `app.security.assetProtocol.scope` — Tauri answers 403 for any path
//!    outside the scope (`protocol/asset.rs`: "not configured to allow").
//!    The scope used to list `$APPDATA/Octavius/**` while storage lives under
//!    `$APPDATA/studio.octavius.editor/**`, so EVERY stored file 403'd: blank
//!    Source Monitor, blank library thumbnails, `Audio element error: {}`.
//! 2. The CSP — with no `media-src` directive, `<video>`/`<audio>` fall back
//!    to `default-src 'self'` (cross-origin asset URL blocked), and
//!    `connect-src` without the asset origin blocks the `fetch()` that audio
//!    extraction decodes.
//!
//! These tests read the shipped `tauri.conf.json` and prove both layers cover
//! project storage, deriving the storage root from the config's own
//! `identifier` (the same value Tauri uses for `app_data_dir()`).

use serde_json::Value;
use std::collections::HashMap;

fn config() -> Value {
    let raw = include_str!("../tauri.conf.json");
    serde_json::from_str(raw).expect("tauri.conf.json must parse")
}

/// Expand the `$VAR` prefixes Tauri's path parser understands, then normalize
/// separators so matching is separator-agnostic (mirrors `push_pattern`'s
/// component re-collection for `/**`-suffixed patterns).
///
/// CRITICAL Tauri semantic, verified against `path/desktop.rs` + `path/mod.rs`
/// in the vendored Tauri 2.11.5: `$APPDATA` resolves through
/// `app_data_dir()`, which is `data_dir() + "/" + bundle identifier`. The
/// identifier is ALREADY inside `$APPDATA` — a scope entry of
/// `$APPDATA/<identifier>/**` doubles it and matches nothing. Storage lives
/// at `$APPDATA/projects/…`, so that is the narrow correct entry.
fn expand_pattern(pattern: &str, appdata_incl_identifier: &str, home: &str) -> String {
    let expanded = pattern
        .replace("$APPDATA", appdata_incl_identifier)
        .replace("$HOME", home);
    expanded.replace('\\', "/")
}

/// True when a `/**`-suffixed (or exact) scope pattern covers `candidate`,
/// mirroring `Scope::is_allowed` for the recursive patterns this config uses.
fn scope_covers(pattern: &str, candidate: &str) -> bool {
    let p = pattern.replace('\\', "/");
    let c = candidate.replace('\\', "/");
    if let Some(prefix) = p.strip_suffix("/**") {
        c == prefix || c.starts_with(&format!("{prefix}/"))
    } else if let Some(prefix) = p.strip_suffix("/*") {
        // Single `*`: one level only (require_literal_separator).
        c.starts_with(&format!("{prefix}/"))
            && !c[prefix.len() + 1..].contains('/')
    } else {
        p == c
    }
}

fn stored_candidate(appdata_incl_identifier: &str) -> String {
    // `<app_data>/projects/project-<id>/assets/<hash16>.<ext>`: the exact
    // shape `octavius_assets_init` + `project_assets_dir` produce, where
    // `<app_data>` already ends in the bundle identifier.
    format!("{appdata_incl_identifier}/projects/project-abc123/assets/deadbeef12345678.mp4")
}

fn csp_directives(csp: &str) -> HashMap<String, Vec<String>> {
    let mut map = HashMap::new();
    for part in csp.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let mut words = part.split_whitespace();
        if let Some(name) = words.next() {
            map.insert(name.to_string(), words.map(|w| w.to_string()).collect());
        }
    }
    map
}

#[test]
fn project_storage_is_inside_the_asset_protocol_scope() {
    let cfg = config();
    let identifier = cfg
        .get("identifier")
        .and_then(Value::as_str)
        .expect("config must carry the bundle identifier Tauri derives app_data_dir from");
    let scope = cfg
        .pointer("/app/security/assetProtocol/scope")
        .and_then(Value::as_array)
        .expect("assetProtocol.scope must be present");
    assert!(
        cfg.pointer("/app/security/assetProtocol/enable")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        "asset protocol must stay enabled: every media src is an asset URL",
    );

    // Fake but structurally faithful bases: `$APPDATA` expands to the
    // app-data dir WITH the identifier (`.../Roaming/<identifier>` on
    // Windows); what matters is that nesting, not the real username.
    let roaming = if cfg!(windows) {
        "C:/Users/test/AppData/Roaming"
    } else {
        "/home/test/.config"
    };
    let home = if cfg!(windows) {
        "C:/Users/test"
    } else {
        "/home/test"
    };
    let appdata = format!("{roaming}/{identifier}");
    let candidate = stored_candidate(&appdata);
    let covers = |pattern: &str| {
        scope_covers(&expand_pattern(pattern, &appdata, home), &candidate)
    };
    let covered = scope
        .iter()
        .filter_map(Value::as_str)
        .any(covers);
    assert!(
        covered,
        "no assetProtocol.scope entry covers project storage ({candidate}); \
         the webview gets 403 for every stored file — blank Source Monitor, \
         blank thumbnails, failing audio extraction. Scope is: {scope:?}",
    );
    // Pin the two known-wrong shapes: the legacy entry that never matched,
    // and the doubled-identifier entry (`$APPDATA` already contains it).
    let doubled = format!("$APPDATA/{identifier}/**");
    for wrong in ["$APPDATA/Octavius/**".to_string(), doubled] {
        assert!(
            !covers(&wrong),
            "{wrong} must NOT be mistaken for project-storage coverage \
             (candidate: {candidate})",
        );
    }
}

#[test]
fn csp_allows_asset_urls_for_media_elements_and_fetch() {
    let cfg = config();
    let csp = cfg
        .pointer("/app/security/csp")
        .and_then(Value::as_str)
        .expect("csp must be present");
    let dirs = csp_directives(csp);

    // `<video>`/`<audio>` consult `media-src`, falling back to `default-src
    // 'self'` — which blocks the cross-origin asset URL. A dedicated
    // directive must exist and name the asset origin on both URL shapes
    // Tauri emits (http form on Windows, `asset:` form elsewhere).
    let media = dirs.get("media-src").expect(
        "csp must define media-src: without it <video>/<audio> fall back to \
         default-src 'self' and refuse http://asset.localhost sources",
    );
    for origin in ["http://asset.localhost", "asset:"] {
        assert!(
            media.iter().any(|s| s == origin),
            "media-src must allow {origin} (got {media:?}); \
             otherwise newly imported video cannot display in the Source Monitor",
        );
    }
    assert!(
        !media.iter().any(|s| s == "*" || s == "https:"),
        "media-src must not be widened beyond the asset origins (got {media:?})",
    );

    // `extractAudioOnly` fetches the asset URL then decodes it: `connect-src`
    // must name the asset origin too.
    let connect = dirs.get("connect-src").expect("connect-src must be present");
    assert!(
        connect.iter().any(|s| s == "http://asset.localhost"),
        "connect-src must allow http://asset.localhost (got {connect:?}); \
         otherwise fetch() of the source fails and audio extraction cannot decode",
    );

    // No weakening elsewhere: images keep working and object-src stays shut.
    let img = dirs.get("img-src").expect("img-src must be present");
    assert!(img.iter().any(|s| s == "http://asset.localhost"));
    let object = dirs.get("object-src").expect("object-src must be present");
    assert!(object.iter().any(|s| s == "'none'"));
}
