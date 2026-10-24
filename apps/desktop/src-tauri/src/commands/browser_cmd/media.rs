//! Domain module: media.rs

use crate::*;
use super::super::*;

/// GATE 8: browser-grounded web search (DDG primary + Bing fallback, no key).
/// Runs over the embedded browser: the command ensures the host, the search
/// runs in persistent visible tabs, and intermediate observations are NOT
/// emitted ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the UI receives the normalized report only (the tabs themselves
/// are the visible evidence). The legacy worker is unreachable from here by
/// construction: `web_search` takes the host, not a fallback.
#[tauri::command]
pub(crate) fn octavius_web_search(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	query: String,
	count: Option<u8>,
) -> Result<browser::search::WebSearchReport, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "agent-search")?;
	browser::search::web_search(
		&mut state.browser.lock(),
		&state.browser_host,
		&app,
		query,
		count,
	)
}

/// Where a freshly opened embedded browser lands.
///
/// Browser-first research starts on a real search engine, never on a blank
/// tab and never on a provider site: the agent must discover sources through
/// search, not jump to Pexels because an API named it. DuckDuckGo is the
/// default because it needs no account and throws the fewest auth walls at an
/// automation-shaped client ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the exact friction the Cloudflare loop taught us
/// to avoid. Only used on a fresh `browser_open` (the host was not live, so
/// the tab is necessarily blank); resumed sessions are never navigated.
pub const DEFAULT_SEARCH_ENGINE: &str = "https://duckduckgo.com/";

/// GATE 10: native stock-media search (Pexels adapter). The API key is a
/// transient per-call argument (session BYOK) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never persisted. With a key,
/// the Pexels API serves rich metadata. Without a key this adapter fails
/// closed (AI_MEDIA_KEY_REQUIRED); keyless discovery is browser-first
/// research, not a second Pexels browser (Phase 13). The packaged app stays
/// off the Next `/api/media-search` route.
#[tauri::command]
pub(crate) async fn octavius_media_search(
    query: String,
    page_size: Option<u32>,
    page: Option<u32>,
    api_key: String,
) -> Result<media_search::MediaSearchResponse, String> {
    if query.trim().chars().count() < 2 {
        return Err("AI_MEDIA_INVALID_INTENT: search query is empty".into());
    }
    // Phase 13: the keyless Pexels browser scraper is retired — it opened
    // persistent visible tabs outside the research coordinator's tab budget.
    // This is now an API-only adapter; keyless discovery belongs to
    // browser-first research (research_start / research_expand), which is
    // accounted. With no key, `pexels_search` fails closed with
    // AI_MEDIA_KEY_REQUIRED.
    let client = reqwest::Client::builder()
        .user_agent("Octavius-MediaSearch/1.0")
        .build()
        .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
    media_search::pexels_search(
        &client,
        &api_key,
        query.trim(),
        page.unwrap_or(1),
        page_size.unwrap_or(12),
    )
    .await
}

/// GATE 10: native stock-media fetch + import. Downloads a file URL
/// server-side (https-only, public hosts, media types, 200 MiB cap) into the
/// download root, then commits through the SAME import tail as browser
/// downloads. Keeps the packaged app off `/api/research/download`.
#[tauri::command]
pub(crate) async fn octavius_media_fetch(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
    file_name: Option<String>,
    source_page_url: Option<String>,
) -> Result<ImportResult, String> {
    let download_root = state.browser.lock().download_root().clone();
    std::fs::create_dir_all(&download_root)
        .map_err(|error| format!("AI_MEDIA_FETCH_FAILED: cannot stage download: {error}"))?;
    let name = file_name
        .filter(|name| !name.trim().is_empty())
        .or_else(|| {
            url.split(['/', '?', '#'])
                .next_back()
                .filter(|segment| !segment.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "download".into());
    let dest = media_fetch::staging_path(&download_root, &name);
    let client = reqwest::Client::builder()
        .user_agent("Octavius-MediaFetch/1.0")
        .build()
        .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
    media_fetch::fetch_to_file(&client, url.trim(), &dest).await?;
    let filename = dest
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("download")
        .to_owned();
    let hash =
        octavius_media::media_hash::sha256_of_file(&dest).map_err(|error| format!("{error:#}"))?;
    let provenance = browser_asset_provenance(Some(url), source_page_url, None, filename, hash);
    commit_staged_import(&app, &state, &dest, provenance, None)
}

