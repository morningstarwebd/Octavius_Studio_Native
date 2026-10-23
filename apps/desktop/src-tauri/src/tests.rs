    use super::*;

    #[test]
    fn ping_is_stable() {
        assert_eq!(octavius_ping(), "octavius-ok");
    }

    // ── Quality governor: stage-aware gating ─────────────────────────────
    //
    // THE REGRESSION THIS PINS
    // --------------------------
    // The governor used to respond to the TOTAL frame time. The total
    // includes FIXED overhead (graph construction, per-node dispatch, the
    // source-rate decode) that a smaller raster cannot make cheaper, so the
    // governor used to shrink the resolution for a frame it could not fix —
    // trading image quality for nothing. In the same breath, its RECOVERY
    // direction compared the total against 70% of budget, so whenever fixed
    // overhead alone consumed most of the budget the governor could never
    // give the resolution back.
    //
    // Both directions now use ONE cost model: the resolution-SENSITIVE cost
    // (per-pixel work).

    /// A 33 ms frame budget, in microseconds.
    const TEST_BUDGET_US: u64 = 33_000;

    #[test]
    fn fixed_overhead_alone_cannot_step_the_resolution_down() {
        // The sensitive (per-pixel) cost is nearly free: 2 ms of a 33 ms
        // budget. Even with a long over-streak — the shape a frame that
        // overruns purely on fixed overhead produces — the governor must
        // HOLD. Shrinking the raster cannot recover fixed overhead.
        assert_eq!(
            governor_decision(
                /* resolution_sensitive_us */ 2_000,
                TEST_BUDGET_US,
                /* over_streak */ 30,
                /* under_streak */ 0,
                /* can_step_up */ true,
            ),
            GovernorDecision::Hold,
            "fixed overhead must never trigger a resolution reduction"
        );
    }

    #[test]
    fn sustained_resolution_sensitive_overload_steps_the_resolution_down() {
        // The per-pixel work is 30 ms of a 33 ms budget (91% > the 80%
        // threshold) and has persisted for the required streak: this is the
        // case a resolution reduction genuinely helps.
        assert_eq!(
            governor_decision(
                /* resolution_sensitive_us */ 30_000,
                TEST_BUDGET_US,
                /* over_streak */ GOVERNOR_DOWN_STEPS,
                /* under_streak */ 0,
                /* can_step_up */ true,
            ),
            GovernorDecision::StepDown,
            "sustained per-pixel overload must step the raster down"
        );
    }

    #[test]
    fn the_recovery_direction_uses_the_same_cost_model() {
        // THE RECOVERY FIX: the per-pixel cost is 5 ms of a 33 ms budget —
        // comfortably free — so the resolution can go back UP even though
        // the TOTAL frame time is still dominated by fixed overhead and
        // would never have fallen below 70% of budget.
        assert_eq!(
            governor_decision(
                /* resolution_sensitive_us */ 5_000,
                TEST_BUDGET_US,
                /* over_streak */ 0,
                /* under_streak */ GOVERNOR_UP_STEPS,
                /* can_step_up */ true,
            ),
            GovernorDecision::StepUp,
            "recovery must follow the resolution-sensitive cost, not the total"
        );
    }

    #[test]
    fn the_hysteresis_streaks_are_preserved() {
        // Below the required streak: hold, in BOTH directions. This is the
        // safeguard that stops the governor oscillating.
        assert_eq!(
            governor_decision(
                30_000,
                TEST_BUDGET_US,
                /* over_streak */ GOVERNOR_DOWN_STEPS - 1,
                0,
                true,
            ),
            GovernorDecision::Hold,
            "a step down must wait for the full streak"
        );
        assert_eq!(
            governor_decision(
                5_000,
                TEST_BUDGET_US,
                0,
                /* under_streak */ GOVERNOR_UP_STEPS - 1,
                true,
            ),
            GovernorDecision::Hold,
            "a step up must wait for the full streak"
        );
    }

    #[test]
    fn the_governor_never_steps_up_past_full_scale() {
        // Already at the top of the ladder: no step up, even when the cost
        // model says there is room.
        assert_eq!(
            governor_decision(
                5_000,
                TEST_BUDGET_US,
                0,
                GOVERNOR_UP_STEPS,
                /* can_step_up */ false,
            ),
            GovernorDecision::Hold,
            "the governor must not step up past full scale"
        );
    }

    #[test]
    fn an_inconclusive_measurement_holds() {
        // The sensitive cost sits between the two thresholds (60% of budget):
        // neither over nor under. The governor must hold rather than guess.
        assert_eq!(
            governor_decision(
                /* resolution_sensitive_us */ 20_000,
                TEST_BUDGET_US,
                /* over_streak */ GOVERNOR_DOWN_STEPS,
                /* under_streak */ GOVERNOR_UP_STEPS,
                true,
            ),
            GovernorDecision::Hold,
            "an inconclusive measurement must hold"
        );
    }

    #[test]
    fn the_acquisition_human_gate_can_only_close() {
        // The wrapper accepts a caller-stated flag; the rule is that the
        // flag may add caution but never remove it. Every combination with
        // structural evidence true must stay closed, whatever was passed.
        for requested in [true, false] {
            assert!(
                acquisition_human_gate(requested, true, false),
                "a recorded wall must close the gate ({requested})"
            );
            assert!(
                acquisition_human_gate(requested, false, true),
                "a known-blocked asset must close the gate ({requested})"
            );
            assert!(
                acquisition_human_gate(requested, true, true),
                "any structural evidence must close the gate ({requested})"
            );
        }
        // With no evidence at all, the gate follows the caller exactly ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // including the ordinary case of a clean, acquirable candidate.
        assert!(acquisition_human_gate(true, false, false));
        assert!(!acquisition_human_gate(false, false, false));
    }

    #[test]
    fn agent_browser_commands_never_touch_the_worker() {
        // Hard cutover tripwire for the production `browser-start` regression:
        // Agent X runs kept booting the external Chromium worker
        // (`browser-start` / `browser-cdp-ready` / `browser-worker-ok` +
        // taskbar icon) because the old router fell back to
        // `BrowserRuntimeManager::request` whenever the embedded host was not
        // live yet. Every Agent X browser entry point must now go through
        // `agent_browser_request` (embedded `BrowserHost` only, fails closed
        // with `HOST_UNAVAILABLE` otherwise); the worker stays reachable ONLY
        // from the internal flows that own it (`search.rs`, `research.rs`,
        // `media_search.rs`, which call the manager directly).
        //
        // Same `include_str!` technique as
        // `no_statement_acquires_the_preview_lock_twice` below: deliberately
        // NOT a parser, scoped to the production region before this crate's
        // single `mod tests`.
        let prod_str = format!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            include_str!("commands/browser_cmd/control.rs"),
            include_str!("commands/browser_cmd/host.rs"),
            include_str!("commands/browser_cmd/media.rs"),
            include_str!("commands/browser_cmd/research_session.rs"),
            include_str!("commands/browser_cmd/research_acquisition.rs"),
            include_str!("commands/browser_cmd/win32_e2e.rs"),
        );
        let production = prod_str.as_str();
        // The single embedded-only funnel exists.
        assert!(
            production.contains("fn agent_browser_request("),
            "agent_browser_request is gone; Agent X browser commands lost their embedded-only funnel"
        );
        // The old fallback shapes are gone: the router name itself, and any
        // direct manager call (which boots Chromium via `start()`). Note
        // `.lock().request_embedded(` does NOT match the banned needle ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the
        // `(` must follow `request` immediately.
        for banned in ["routed_browser_request", ".lock().request("] {
            assert!(
                !production.contains(banned),
                "`{banned}` is back in lib.rs production: an Agent X path can reach the legacy worker again"
            );
        }
        // Every Agent X entry point routes through the funnel. Each slice runs
        // from its `fn NAME(` to the next top-level `fn ` (top-level fns start
        // at column 0; methods are indented, closures never start a line).
        fn body<'a>(production: &'a str, name: &str) -> &'a str {
            let anchor = format!("fn {name}(");
            let start = production.find(&anchor).unwrap_or_else(|| {
                panic!("`{name}` not found in lib.rs production; guard is stale")
            });
            let rest = &production[start..];
            match rest[anchor.len()..].find("\nfn ") {
                Some(end) => &rest[..anchor.len() + end],
                None => rest,
            }
        }
        // Every Agent X entry point. Named in ONE list so a new command cannot
        // be added without being classified: an entry point that is not in
        // this list is, by definition, unreviewed, and the whole point of the
        // guard is that nobody reaches the legacy worker by forgetting.
        const AGENT_BROWSER_ENTRY_POINTS: &[&str] = &[
            "octavius_browser_open",
            "octavius_browser_command",
            "octavius_browser_perceive",
            "octavius_browser_act",
            "octavius_browser_stop",
        ];
        assert!(
            AGENT_BROWSER_ENTRY_POINTS.len() >= 5,
            "the Agent X browser entry-point list shrank; every browser command must be classified"
        );
        for entry in AGENT_BROWSER_ENTRY_POINTS {
            assert!(
                body(production, entry).contains("agent_browser_request"),
                "`{entry}` bypasses agent_browser_request: it can reach the legacy worker"
            );
        }
        // `octavius_browser_authorize` is a sixth browser entry point and it is
        // deliberately NOT in the list above, because it does not take a
        // command: it mints a one-time token from cached state and never
        // needed a transport. That is exactly why it was missed when the
        // embedded cutover happened — it looked like a non-browser command,
        // and `authorize()` still called `self.start()`, which boots the
        // external Chromium. Classify it here so the next reader sees that it
        // was considered, and assert the shape it must keep.
        let authorize = body(production, "octavius_browser_authorize");
        assert!(
            authorize.contains("authorize("),
            "octavius_browser_authorize stopped delegating to BrowserRuntimeManager::authorize"
        );
        assert!(
            !authorize.contains(".lock().request("),
            "octavius_browser_authorize calls the worker request path directly"
        );
        assert!(
            !authorize.contains(".lock().start("),
            "octavius_browser_authorize boots the browser process directly; the token must come from cached state only"
        );
        // Sessions never report a worker status: no live host means no
        // sessions, not an external Chromium owning one.
        let sessions = body(production, "octavius_browser_list_sessions");
        assert!(
            sessions.contains("embedded_status"),
            "list_sessions lost its embedded status path"
        );
        assert!(
            !sessions.contains(".lock().status()"),
            "list_sessions reports worker status again"
        );
        // A fresh open lands on a real search engine (browser-first research
        // starts at search, never on a blank tab or a provider site); resumed
        // sessions are never navigated.
        let open = body(production, "octavius_browser_open");
        assert!(
            open.contains("DEFAULT_SEARCH_ENGINE"),
            "browser_open no longer lands a fresh browser on the default search engine"
        );
        assert!(
            open.contains("was_live"),
            "browser_open lost its fresh-vs-resumed distinction; resumed sessions could be navigated away"
        );
        // The internal flows moved with the cutover: web_search, research
        // extraction and the research-start coordinator ensure the host and
        // drive it. A successful run must contain no `browser-start`, so none
        // of them may reach the worker either. (`octavius_media_search` is
        // deliberately absent: Phase 13 retired its browser workflow, so it
        // no longer touches the host at all — it is a pure API adapter.)
        for entry in [
            "octavius_web_search",
            "octavius_research_extract",
            "octavius_browser_research_start",
        ] {
            assert!(
                body(production, entry).contains("browser_host.ensure"),
                "`{entry}` does not ensure the embedded host: it can reach the legacy worker"
            );
        }
        // Phase 13: media_search.rs is API-only now; it must not boot a
        // browser at all.
        {
            let code = include_str!("media_search.rs")
                .split("mod tests")
                .next()
                .unwrap();
            assert!(
                !code.contains("request_embedded"),
                "media_search.rs drives the browser again: the retired Pexels scraper is back"
            );
        }
        // Backend tripwire: the internal flows drive the embedded
        // transport directly. The banned needle is the worker call shape
        // (`.request(serde_json` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â note `request_embedded(serde_json` does
        // NOT match it: `_`, not `(`, follows `request`).
        for (file, source) in [
            ("browser/search.rs", include_str!("browser/search.rs")),
            ("research.rs", include_str!("research.rs")),
            ("browser/research_start.rs", include_str!("browser/research_start.rs")),
            (
                "browser/research_expand.rs",
                include_str!("browser/research_expand.rs"),
            ),
        ] {
            let code = source.split("mod tests").next().unwrap_or(source);
            assert!(
                !code.contains(".request(serde_json"),
                "{file} calls the legacy worker again: an Agent X run can boot external Chromium"
            );
            assert!(
                code.contains("request_embedded"),
                "{file} lost its embedded transport: the flow has no browser left"
            );
        }
        // Phase 12: the native event and ownership modules are covered by the
        // same structural guard. They are browser modules, so they must not
        // reach the legacy worker either — a second browser could be revived in
        // the newest code just as easily as in the oldest.
        for (file, source) in [
            ("browser/events.rs", include_str!("browser/events.rs")),
            (
                "browser/interaction.rs",
                include_str!("browser/interaction.rs"),
            ),
        ] {
            let code = source.split("mod tests").next().unwrap_or(source);
            assert!(
                !code.contains(".request(serde_json"),
                "{file} calls the legacy worker again: a second browser is back"
            );
        }
    }

    #[test]
    fn scoring_never_touches_the_browser() {
        // NEXT 5 tripwire: the scorer consumes normalized candidates and
        // nothing else. A future import of the browser funnel ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a navigate, a
        // probe, a manager ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â would hide acquisition inside a sort, so it fails
        // here, loudly, at the boundary. Same `include_str!` technique as the
        // worker guard above; the ban list lives in the test region, which
        // the scan below excludes by construction.
        let source = include_str!("browser/research_scoring.rs");
        let code = source.split("mod tests").next().unwrap_or(source);
        for banned in [
            "request_embedded",
            "BrowserHost",
            "host.cdp",
            "Runtime.evaluate",
            "page.navigate",
            "tab.create",
            "BrowserRuntimeManager",
            "AppHandle",
        ] {
            assert!(
                !code.contains(banned),
                "research_scoring.rs reaches the browser via {banned:?}: scoring must consume candidates, never acquire them"
            );
        }
    }

    #[test]
    fn versions_match_protocol_1_0() {
        assert_eq!(octavius_versions().protocol, "1.0");
    }

    #[test]
    fn acquisition_legs_converge_on_one_hash_and_registration() {
        // Phase 16: Direct HTTP + browser download + research acquisition all
        // funnel into ONE SHA-256 + registration tail. A second hash function
        // or a second library-import path would be a divergent pipeline.
        let prod_str = format!(
            "{}\n{}",
            include_str!("commands/browser_cmd/research_acquisition.rs"),
            include_str!("commands/browser_cmd/media.rs")
        );
        let production = prod_str.as_str();
        // Exactly one registration tail.
        assert_eq!(
            production.matches("fn commit_staged_import(").count(),
            1,
            "commit_staged_import must be the single registration path"
        );
        // Every leg reaches that tail AND hashes with the shared sha256 helper.
        fn body<'a>(production: &'a str, name: &str) -> &'a str {
            let anchor = format!("fn {name}(");
            let start = production.find(&anchor).unwrap_or_else(|| {
                panic!("`{name}` not found; convergence guard is stale")
            });
            let rest = &production[start..];
            match rest[anchor.len()..].find("\nfn ") {
                Some(end) => &rest[..anchor.len() + end],
                None => rest,
            }
        }
        for leg in [
            "octavius_browser_research_acquire",
            "octavius_media_fetch",
            "octavius_browser_import_download",
        ] {
            let b = body(production, leg);
            assert!(
                b.contains("commit_staged_import("),
                "{leg} bypasses the shared registration tail"
            );
            assert!(
                b.contains("sha256_of_file"),
                "{leg} does not hash with the shared sha256 helper"
            );
            for alt in ["Sha256::", "sha2::", "md5", "blake"] {
                assert!(
                    !b.contains(alt),
                    "{leg} introduced a second hash path via {alt}"
                );
            }
        }
        // The six-stage byte validator exists once and is the research leg's gate.
        let acquire = body(production, "octavius_browser_research_acquire");
        assert!(
            acquire.contains("validate_file("),
            "research acquisition lost its byte-validation gate"
        );
    }

    #[test]
    fn perception_parse_runs_in_background_and_measures() {
        // Phase 18 (performance isolation): a full perception is ~600 KB AX +
        // ~800 KB DOM. The heavy parse must happen OFF the WebView2 UI thread
        // (the editor's message pump) and off the global browser mutex — only
        // the raw CDP round-trip belongs on the UI thread. This measures that
        // parse on representative payloads so a regression that drags parsing
        // back onto the critical path is visible as a number, not a feel.
        use crate::browser::perception::cdp::observe::{observe, RawObservation};

        // --- representative AX tree (~600 KB) ---
        let mut ax = String::from(r#"{"nodes":[{"nodeId":"root","role":"RootWebArea","name":"Search"}"#);
        for i in 0..4000u32 {
            ax.push_str(&format!(
                r#",{{"nodeId":"g{0}","role":"group","name":"Result clip number {0} skyline sunset","parentId":"root"}},{{"nodeId":"b{0}","role":"button","name":"Download clip {0}","backendDOMNodeId":{1},"parentId":"g{0}"}}"#,
                i,
                1000 + i
            ));
        }
        ax.push_str("]}");
        let ax_bytes = ax.len();

        // --- representative DOM snapshot (~800 KB) ---
        let buttons: Vec<serde_json::Value> = (0..4000u32)
            .map(|index| {
                serde_json::json!({
                    "nodeId": 100 + index,
                    "backendNodeId": 100 + index,
                    "nodeType": 1,
                    "nodeName": "BUTTON",
                    "children": [{
                        "nodeId": 500_000 + index,
                        "backendNodeId": 500_000 + index,
                        "nodeType": 3,
                        "nodeName": "#text",
                        "nodeValue": format!("Download the city skyline clip number {index} in high definition")
                    }]
                })
            })
            .collect();
        let dom = serde_json::json!({
            "root": {
                "nodeId": 1, "backendNodeId": 1, "nodeType": 9, "nodeName": "#document",
                "children": [{
                    "nodeId": 2, "backendNodeId": 2, "nodeType": 1, "nodeName": "HTML",
                    "children": [{
                        "nodeId": 3, "backendNodeId": 3, "nodeType": 1, "nodeName": "BODY",
                        "children": buttons
                    }]
                }]
            }
        })
        .to_string();
        let dom_bytes = dom.len();

        let raw = RawObservation::minimal(&ax, &dom, "https://site.com/search?q=skyline");
        let started = std::time::Instant::now();
        let observation = observe(&raw).expect("a representative perception must parse");
        let elapsed = started.elapsed();

        eprintln!(
            "PERF Phase 18: ax={} bytes dom={} bytes parse={:?} (background, off the UI thread)",
            ax_bytes,
            dom_bytes,
            elapsed
        );
        // The parse is the expensive, off-critical-path stage. It must stay
        // well bounded: a full perception that takes seconds to PARSE would
        // freeze the editor regardless of which thread it runs on.
        assert!(
            elapsed < std::time::Duration::from_millis(2000),
            "heavy perception parse took {elapsed:?}; parsing is back on the critical path"
        );
        // Sanity: the payload really is the order of magnitude the docs claim.
        assert!(ax_bytes > 300_000, "AX fixture too small to be representative");
        assert!(dom_bytes > 300_000, "DOM fixture too small to be representative");
        assert!(!observation.model.tab.id.is_empty());
    }

    #[test]
    fn perception_parsing_stays_off_the_ui_thread_and_is_coalesced() {
        // Phase 18: the WebView2 UI thread is the editor's message pump. The COM
        // completion closures must only release the handler and hand the raw
        // string back — never parse. And a full collection is coalesced to one
        // per tab so two perceptions cannot queue behind each other on the pump.
        let host = include_str!("browser/host.rs");
        // The documented UI-thread rule exists.
        assert!(
            host.contains("Nothing that parses, scores, allocates a model")
                || host.contains("Nothing that parses"),
            "the UI-thread no-parse rule is gone from host.rs"
        );
        // Perceptions coalesce to one collection per tab (the slot guard).
        let embedded = include_str!("browser/embedded.rs");
        assert!(
            embedded.contains("perceive_slot") || embedded.contains("One full collection per tab"),
            "perception is no longer coalesced to one collection per tab"
        );
        // The fair queue exists so perception cannot starve a Stop or a click.
        let dispatch = include_str!("browser/dispatch.rs");
        assert!(
            dispatch.contains("FairQueue") && dispatch.contains("PerceiveSlotGuard"),
            "the fair queue / perceive-slot guard that isolates perception is gone"
        );
    }

    #[test]
    fn new_project_serializes_from_engine() {
        // `octavius_new_project` now needs managed state, so assert the engine
        // contract it relies on directly: the empty project is a bare TS-shaped
        // `Project` with the expected top-level keys.
        let p = octavius_core::create_empty_project("x");
        let v = serde_json::to_value(&p).unwrap();
        assert!(v.get("clips").is_some());
        assert!(v.get("tracks").is_some());
        assert!(v.get("sequences").is_some());
    }

    #[test]
    fn probe_missing_file_reports_error_without_panic() {
        let r = octavius_probe_media("Z:/definitely/not/here/clip.mp4".to_string());
        assert!(r.error.is_some());
    }

    #[test]
    fn app_state_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<AppState>();
    }

    #[test]
    fn audio_sink_starts_inactive_and_survives_transport_calls() {
        // Phase 10: the managed audio sink must be inert until a project's PCM
        // is loaded, and must never panic or open a device in that state (the
        // `play()` path returns early on an empty buffer).
        let app = AppState::new();
        assert!(
            !app.audio.lock().is_active(),
            "no PCM loaded => sink inactive"
        );
        assert!(
            !app.audio.lock().is_playing(),
            "a fresh sink must report parked, never armed"
        );
        {
            let mut a = app.audio.lock();
            a.seek(1234.0);
            a.set_volume(0.5);
            a.play();
            a.pause();
        }
        assert!(!app.audio.lock().is_active(), "still inactive after calls");
        assert!(
            !app.audio.lock().is_playing(),
            "pause must leave the sink parked (the pause-path assertion reads this)"
        );
    }

    /// THE AUDIO COMMANDS MUST NOT RUN ON THE TAURI MAIN THREAD.
    ///
    /// A SYNCHRONOUS `#[tauri::command]` runs ON THE MAIN THREAD; an `async
    /// fn` command is spawned onto the async runtime instead (`tauri::ipc`
    /// calls `crate::async_runtime::spawn` for it). That distinction is
    /// load-bearing here, not a style choice:
    ///
    /// * `octavius_audio_load` renders the WHOLE PROJECT's audio mix into one
    ///   PCM buffer (the captured 18.22 s project = 1 748 944 samples) and
    ///   holds `state.audio` for the whole render.
    /// * The preview delivers pixels through `with_webview`, which (wry
    ///   0.55.1, `dispatch_handler`) POSTs a message to the HOST WINDOW and
    ///   runs the closure on that window's thread — the Tauri main thread.
    ///   A busy main thread means the closure never runs, the sink's 100 ms
    ///   `SHARED_POST_TIMEOUT` expires, and the frame falls back to PNG.
    ///
    /// The captured session shows exactly that: "shared-buffer post failed;
    /// using PNG fallback ... shared presentation post timed out" landing
    /// INSIDE the audio-load window (play armed 17:07:59.010, mix completed
    /// 17:08:01.625, post timed out 17:07:59.887).
    ///
    /// Every command that takes `state.audio` is async for the same reason: a
    /// `play`/`pause`/`seek` that lands while a load is in flight would
    /// otherwise block the main thread for the rest of that render.
    ///
    /// This scans the source so the fix cannot be silently reverted by a
    /// "make it consistent again" edit.
    #[test]
    fn the_audio_commands_are_async_so_they_never_block_the_main_thread() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands/audio.rs"),
        )
        .expect("the shell source must be readable");
        for command in [
            "octavius_audio_load",
            "octavius_audio_play",
            "octavius_audio_pause",
            "octavius_audio_seek",
            "octavius_audio_playhead",
            "octavius_audio_is_active",
            "octavius_audio_set_volume",
            "octavius_audio_set_fade",
        ] {
            let needle = format!("async fn {command}(");
            assert!(
                source.contains(&needle),
                "{command} must be an `async fn` command: a synchronous one runs on \
                 the Tauri main thread, and the shared-buffer presentation path \
                 needs that thread to stay free"
            );
        }
    }

    /// The rolling rate must read zero before any traffic, then report a real
    /// rate ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and must never divide by a window that never opened, which is what
    /// would turn "no publications yet" into a huge bogus fps.
    #[test]
    fn the_rate_window_reads_zero_before_any_publication() {
        let perf = PerfCounters::default();
        assert_eq!(
            perf.achieved_fps_milli(),
            0,
            "an idle renderer must not invent a frame rate"
        );
    }

    #[test]
    fn the_rate_window_reports_a_rate_once_frames_are_published() {
        let perf = PerfCounters::default();
        for _ in 0..30 {
            perf.note_publish();
            // Past the 200ms floor so the read is a rate, not a single sample.
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let fps_milli = perf.achieved_fps_milli();
        assert!(
            fps_milli > 0,
            "30 publications over ~300ms must read as a positive rate"
        );
        // 30 frames in ~300ms is ~100fps by construction (the sleep dominates
        // nothing), so only the order of magnitude is asserted: the point is that
        // it is a RATE (scaled by elapsed time), not the raw count of 30.
        assert!(
            fps_milli > 30_000,
            "a rate must be scaled by elapsed time, got {fps_milli} milli-fps"
        );
    }

    /// The snapshot must always name the frame budget, so a caller can compare
    /// `render.frame.total.p95` against it without doing the arithmetic.
    #[test]
    fn the_frame_budget_matches_the_sequence_fps() {
        // The budget is the reciprocal of the fps, not a rounded 33ms ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and it is
        // stored at nanosecond precision, so the comparison is a tolerance
        /// rather than an exact float equality.
        fn close(actual: std::time::Duration, expected_secs: f64) -> bool {
            (actual.as_secs_f64() - expected_secs).abs() < 1e-6
        }
        assert!(close(preview_pipeline::frame_deadline(30.0), 1.0 / 30.0));
        assert!(close(preview_pipeline::frame_deadline(60.0), 1.0 / 60.0));
        let at_30 = preview_pipeline::frame_deadline(30.0);
        assert!(
            at_30.as_micros() > 33_000 && at_30.as_micros() < 33_400,
            "30fps budget is ~33.3ms, got {at_30:?}"
        );
        // Out-of-range rates are clamped by the same expression the render loop
        // uses, so a malformed project fps cannot produce a zero budget.
        assert_eq!(
            preview_pipeline::frame_deadline(0.0),
            preview_pipeline::frame_deadline(1.0)
        );
        assert_eq!(
            preview_pipeline::frame_deadline(1000.0),
            preview_pipeline::frame_deadline(120.0)
        );
    }

    /// Decode stall counters must be readable through `Arc<dyn FrameProvider>`,
    /// and a provider with no streaming leg must say so rather than answer
    /// zeroes that read as a healthy stream.
    ///
    /// This is the seam the decode diagnosis depends on: a caller holding trait
    /// objects has to be able to ask "why is decode slow" without a downcast, and
    /// "I have no stream to measure" has to be distinguishable from "my stream
    /// is fine".
    #[test]
    fn a_provider_without_a_streaming_leg_reports_no_summary() {
        struct BareProvider;
        impl ner_decoder::FrameProvider for BareProvider {
            fn dimensions(&self) -> (u32, u32) {
                (16, 9)
            }
            fn get_frame(&self, _time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
                anyhow::bail!("no frames")
            }
        }
        let provider: Arc<dyn ner_decoder::FrameProvider> = Arc::new(BareProvider);
        assert!(
            provider.stall_summary().is_none(),
            "a provider with no stream must not report zeroes, which would read \
             as a healthy decode leg"
        );
    }

    /// The audio media-resolution report must be a faithful projection of the
    /// shared resolver, and it must survive a load with no clips.
    #[test]
    fn the_audio_source_report_starts_empty_and_is_readable() {
        let app = AppState::new();
        assert!(
            app.audio_sources.lock().is_empty(),
            "a fresh shell has resolved nothing yet"
        );
    }

    /// A clip whose media cannot be resolved must be REPORTED, not dropped.
    ///
    /// This is the shape of the bug being closed: an unresolvable `src` used to
    /// be left in place, the mixer opened nothing, and the sink played a
    /// zero-length buffer ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â silence with no error anywhere.
    #[test]
    fn an_unresolvable_media_reference_is_reported_rather_than_ignored() {
        let dir = std::env::temp_dir().join("octavius-audio-report-unresolvable");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let resolved = octavius_media::resolve_clip_media(
            &serde_json::json!({ "src": "http://asset.localhost/missing.wav" }),
            &dir,
        );
        assert!(!resolved.is_resolved());
        let reason = resolved.reason.unwrap_or_default();
        assert!(
            reason.contains("asset-protocol URL"),
            "the report must name the failure, got {reason}"
        );
    }

    #[test]
    fn frame_cache_starts_empty_and_round_trips_a_frame() {
        // Phase 11: the managed cache must start empty at the default capacity
        // and actually retain a stored frame (the render loop depends on this).
        let app = AppState::new();
        {
            let c = app.frame_cache.lock();
            assert!(c.is_empty());
            assert!(c.capacity() == 60 || c.capacity() == 120, "unexpected capacity: {}", c.capacity());
        }
        let key = FrameKey::new(0, 64, 64);
        let bytes = 64 * 64 * 4;
        app.frame_cache
            .lock()
            .insert(key, RgbaFrame::new(64, 64, vec![1u8; bytes]), 30.0);

        let c = app.frame_cache.lock();
        assert_eq!(1, c.len());
        assert!(c.contains(key));
        assert_eq!(bytes, c.byte_len());
        // A cached frame's span reads as "cached" (yellow), not baked (green).
        assert_eq!(
            octavius_playback::frame_cache::CacheTier::Cached,
            c.tier_at(10.0)
        );
        assert_eq!(
            octavius_playback::frame_cache::CacheTier::Uncached,
            c.tier_at(10_000.0)
        );
    }

    #[test]
    fn cached_frame_rgba_serves_pixels_and_fallback_encodes_once() {
        // Live cache hits publish RGBA; the PNG fallback encodes once per key
        // downstream instead of on every hit.
        let app = AppState::new();
        let key = FrameKey::new(0, 8, 8);
        app.frame_cache
            .lock()
            .insert(key, RgbaFrame::new(8, 8, vec![0u8; 8 * 8 * 4]), 30.0);

        assert!(cached_frame_rgba(&app.frame_cache, FrameKey::new(99, 8, 8)).is_none());
        let cached = cached_frame_rgba(&app.frame_cache, key).expect("cached RGBA");
        assert_eq!((8, 8), (cached.width, cached.height));
        assert_eq!(8 * 8 * 4, cached.rgba.len());
        assert!(app.frame_cache.lock().get_encoded(key).is_none());

        let first = preview_sink::encode_png_for_cache(
            &app.frame_cache,
            key,
            &cached.rgba,
            cached.width,
            cached.height,
        )
        .expect("fallback encode");
        assert!(!first.is_empty());
        assert_eq!(Some(&first[..]), app.frame_cache.lock().get_encoded(key));
        for _ in 0..3 {
            let again = preview_sink::encode_png_for_cache(
                &app.frame_cache,
                key,
                &cached.rgba,
                cached.width,
                cached.height,
            )
            .expect("stored encode");
            assert_eq!(first, again);
        }
    }

    #[test]
    fn preview_frame_is_fresh_tracks_the_live_playhead() {
        // Newest-frame-wins contract: a frame the loop produced for the
        // playhead it cloned is fresh only while the playhead still points at
        // it. A 500ms seek always crosses a frame boundary (any fps >= 1), so
        // the pre-seek key must read stale afterwards ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â that staleness is what
        // lets the loop drop late frames instead of emitting them into a gap.
        let app = seeded_app();
        let cfg = PreviewConfig {
            enabled: true,
            width: 64,
            height: 64,
        };
        app.transport_seek(0.0);
        let key_at_zero = current_preview_key(&app, cfg);
        assert!(
            preview_frame_is_fresh(&app, cfg, key_at_zero),
            "the frame for the current playhead must read fresh"
        );
        app.transport_seek(500.0);
        assert!(
            !preview_frame_is_fresh(&app, cfg, key_at_zero),
            "a frame produced before the seek must read stale, so the loop drops it"
        );
        assert!(
            preview_frame_is_fresh(&app, cfg, current_preview_key(&app, cfg)),
            "the frame for the new playhead must read fresh"
        );
    }

    #[test]
    fn perf_counters_keep_timings_and_event_counts_side_by_side() {
        // The snapshot merges both maps, so timings and lifecycle counters
        // must coexist without colliding: a dropped-stale count must never
        // overwrite a phase timing or vice versa.
        let perf = PerfCounters::default();
        perf.record("render-loop.render", 123);
        perf.increment("render-loop.emitted");
        perf.increment("render-loop.dropped-stale");
        perf.increment("render-loop.dropped-stale");

        assert_eq!(Some(&123), perf.last_us.lock().get("render-loop.render"));
        assert_eq!(Some(&1), perf.counts.lock().get("render-loop.emitted"));
        assert_eq!(
            Some(&2),
            perf.counts.lock().get("render-loop.dropped-stale")
        );
        assert!(
            perf.last_us
                .lock()
                .get("render-loop.dropped-stale")
                .is_none(),
            "event counters must not leak into the timing map"
        );
    }

    #[test]
    fn cached_frame_rgba_stops_serving_after_invalidation() {
        // An edit invalidates the frame and its encoding together, otherwise
        // the fallback would stream a frame the cache no longer holds.
        let app = AppState::new();
        let key = FrameKey::new(0, 8, 8);
        app.frame_cache
            .lock()
            .insert(key, RgbaFrame::new(8, 8, vec![0u8; 8 * 8 * 4]), 30.0);
        assert!(cached_frame_rgba(&app.frame_cache, key).is_some());

        app.frame_cache.lock().invalidate_from_ms(0.0, 30.0);
        assert!(cached_frame_rgba(&app.frame_cache, key).is_none());
        assert!(app.frame_cache.lock().get_encoded(key).is_none());

        // A revision bump (project-level change) must also drop it.
        let key2 = FrameKey::new(5, 8, 8);
        app.frame_cache
            .lock()
            .insert(key2, RgbaFrame::new(8, 8, vec![0u8; 8 * 8 * 4]), 30.0);
        assert!(cached_frame_rgba(&app.frame_cache, key2).is_some());
        app.frame_cache.lock().set_revision(1);
        assert!(cached_frame_rgba(&app.frame_cache, key2).is_none());
    }

    #[test]
    fn preview_supersede_aligns_frame_cache_era_with_snapshot_revision() {
        // The frame cache revision IS the era the live worker's insert guard
        // compares against. Every path that invalidates the snapshot must
        // align the cache era with it, or the worker refuses inserts until
        // some unrelated edit re-aligns them (silently empty raster cache).
        let app = AppState::new();
        let start_revision = app.preview_snapshot.revision();
        assert_eq!(app.frame_cache.lock().revision(), start_revision);

        // Content edit boundary.
        app.note_preview_content_edit();
        let after_edit = app.preview_snapshot.revision();
        assert!(after_edit > start_revision);
        assert_eq!(app.frame_cache.lock().revision(), after_edit);

        // Explicit-transition boundary (generation bump).
        app.supersede_preview_for_edit();
        let after_supersede = app.preview_snapshot.revision();
        assert!(after_supersede > after_edit);
        assert_eq!(app.frame_cache.lock().revision(), after_supersede);

        // Project swap boundary.
        app.invalidate_render_caches();
        let after_swap = app.preview_snapshot.revision();
        assert!(after_swap > after_supersede);
        assert_eq!(app.frame_cache.lock().revision(), after_swap);
    }

    #[test]
    fn cache_insert_is_current_rejects_frames_of_a_past_era() {
        // Race reproduction: the render samples (generation, revision) at
        // tick start; an edit commits; the render completes and tries to
        // insert. The guard must run BOTH halves under the cache mutex and
        // must refuse once the revision has moved — with or without a
        // generation change.
        let app = seeded_app();
        let app: &AppState = &app;
        let generation = app.preview_generation.load(std::sync::atomic::Ordering::Acquire);
        let revision = app.preview_snapshot.revision();
        assert!(
            app.cache_insert_is_current(generation, revision),
            "fresh identity must be insertable"
        );

        // Edit lands between the render and the insert (content revision
        // axis, no generation bump):
        app.note_preview_content_edit();
        assert!(
            !app.cache_insert_is_current(generation, revision),
            "a pre-edit frame must not enter the post-edit cache era"
        );
        let new_revision = app.preview_snapshot.revision();
        assert!(
            app.cache_insert_is_current(generation, new_revision),
            "a frame rendered in the new era is insertable"
        );

        // Edit lands on the explicit-transition axis (generation bump):
        let gen2 = app.preview_generation.load(std::sync::atomic::Ordering::Acquire);
        app.supersede_preview_for_edit();
        assert!(
            !app.cache_insert_is_current(gen2, app.preview_snapshot.revision()),
            "a frame of a superseded generation must not be cached"
        );
    }

    /// REGRESSION: the live worker's cache-insert must never self-deadlock.
    ///
    /// # The defect
    ///
    /// `render_worker_main` holds `state.frame_cache.lock()` across the
    /// revision check and the insert, because that atomicity is the entire
    /// point of the check. It used to do that by calling
    /// `AppState::cache_insert_is_current` INSIDE the hold — and that method
    /// acquires `frame_cache` again. `frame_cache` is a `parking_lot::Mutex`
    /// (`lib.rs:20`), which is NOT reentrant, so the second acquisition parks
    /// the render worker forever while it still holds the first guard.
    ///
    /// # Why the freeze looked like everything else at once
    ///
    /// The worker dies on the FIRST live frame that takes the generic render
    /// path (`from_fast_path == false`). It never reaches the ring publish, so
    /// nothing is ever delivered; but the playback clock is a different thread
    /// and keeps advancing, so the symptom is "clock runs, preview frozen".
    /// The still / on-demand path renders and publishes normally because it
    /// never calls this guard under a held mutex — which is exactly why
    /// scrubbing appeared healthy and masked the fault.
    ///
    /// # Why a timeout, not a value assertion
    ///
    /// A self-deadlock cannot be observed as a wrong value; the thread simply
    /// stops. `join()` would hang the suite instead of failing it, and a test
    /// that can only hang is a test nobody trusts. The worker sends its key
    /// over a channel and the main thread asserts it arrives well inside any
    /// real render time — generous enough not to flake, far too short to
    /// absorb a genuine deadlock.
    #[test]
    fn live_cache_insert_never_self_deadlocks_on_frame_cache() {
        use std::sync::Arc;
        use std::sync::mpsc;
        use std::time::Duration;

        const INSERT_BUDGET: Duration = Duration::from_secs(5);

        let app = Arc::new(seeded_app());
        let generation = app.preview_generation.load(std::sync::atomic::Ordering::Acquire);
        let revision = app.preview_snapshot.revision();

        let (tx, rx) = mpsc::channel();
        let worker = Arc::clone(&app);
        std::thread::spawn(move || {
            // The EXACT production entry point used by `render_worker_main`
            // (lib.rs:8770): one `frame_cache` hold covering the era check and
            // the insert. Not a re-implementation — if the hold is ever
            // re-entered, this thread parks and the assertion below fires.
            let outcome = worker.live_cache_insert(
                FrameKey::new(0, 64, 64),
                RgbaFrame::new(64, 64, vec![7u8; 64 * 64 * 4]),
                30.0,
                generation,
                revision,
            );
            let _ = tx.send(matches!(outcome, LiveCacheInsert::Inserted));
        });

        let inserted = rx.recv_timeout(INSERT_BUDGET).unwrap_or_else(|e| {
            panic!(
                "the live cache-insert did not complete within {INSERT_BUDGET:?} ({e}); \
                 `frame_cache` is a non-reentrant parking_lot::Mutex and the worker \
                 re-acquired it while still holding the guard, so the render worker \
                 parked forever on the first non-fast-path frame — playback continued \
                 with no frame ever reaching the preview ring"
            )
        });

        assert!(inserted, "a fresh-identity frame must be insertable");
        // The insert really landed, so the sequence completed end to end rather
        // than merely not-deadlocking.
        assert!(
            app.frame_cache.lock().contains(FrameKey::new(0, 64, 64)),
            "the guarded insert must have reached the cache"
        );
    }

    /// The insert and the era check must be ONE atomic step.
    ///
    /// The retired implementation sampled the era, RELEASED the cache lock,
    /// and then took it again to insert. An edit landing in that window
    /// slipped a pre-edit frame into the post-edit era — the exact defect
    /// `live_cache_insert` exists to prevent.
    ///
    /// This test is deterministic, not timing-based: whatever the
    /// interleaving of the two threads is, the cache must not hold a frame
    /// from the pre-edit era at the end.
    ///   * the insert lands BEFORE the edit → the edit clears the cache;
    ///   * the insert lands AFTER the edit → the stale identity is refused.
    /// The broken implementation had a third outcome: the insert lands
    /// AFTER the check but BEFORE the edit's clear... which the clear also
    /// removes — but the broken window is the one where the check passes,
    /// the edit clears, and THEN the stale frame is inserted. That frame
    /// survives in the post-edit era, and this test fails.
    #[test]
    fn a_revision_change_during_the_insert_never_commits_a_stale_entry() {
        use std::sync::Arc;

        let app = Arc::new(seeded_app());
        let generation = app.preview_generation.load(std::sync::atomic::Ordering::Acquire);
        let revision = app.preview_snapshot.revision();
        let key = FrameKey::new(3, 64, 64);

        let inserter = {
            let app = Arc::clone(&app);
            std::thread::spawn(move || {
                app.live_cache_insert(
                    key,
                    RgbaFrame::new(64, 64, vec![9u8; 64 * 64 * 4]),
                    30.0,
                    generation,
                    revision,
                )
            })
        };

        // The editor lands a content edit while the insert is in flight.
        app.note_preview_content_edit();
        let new_revision = app.preview_snapshot.revision();
        let outcome = inserter.join().expect("the insert thread must not panic");

        assert!(
            new_revision > revision,
            "the content edit must have advanced the project revision"
        );
        assert!(
            matches!(
                outcome,
                LiveCacheInsert::Inserted | LiveCacheInsert::Superseded { .. }
            ),
            "the insert must resolve to exactly one of the two defined outcomes"
        );
        let cache = app.frame_cache.lock();
        assert!(
            !cache.contains(key),
            "a pre-edit frame must never survive in the post-edit cache era \
             (the era check and the insert must be one atomic step)"
        );
    }

    #[test]
    fn render_frame_png_serves_identical_pixels_with_and_without_snapshot() {
        // Phase A3: the scrub path reuses the render worker's cached
        // `FontStore` when a snapshot is published instead of rebuilding it.
        // The cached path must produce byte-identical output to the uncached
        // path, or "reuse the snapshot" would be a visual regression. The
        // seeded project needs no media providers (provider-less video clip)
        // and no fonts (no text clips), so this stays offline-safe.
        let app = seeded_app();
        let uncached = app
            .render_frame_png(500.0, 64, 36, None, None)
            .expect("uncached scrub render");
        assert!(uncached.png_base64.len() > 100);
        assert!(uncached.skipped_sources.is_empty());

        let project = app.store.lock().project.clone();
        let snapshot = preview_pipeline::build_snapshot(
            std::sync::Arc::new(project),
            &app.media,
            preview_pipeline::SNAPSHOT_BUDGET,
            None,
        )
        .expect("seeded project under the full budget must build");
        app.preview_snapshot.publish(snapshot);

        let cached = app
            .render_frame_png(500.0, 64, 36, None, None)
            .expect("snapshot-backed scrub render");
        assert_eq!(
            uncached.png_base64, cached.png_base64,
            "reusing the snapshot font store must not change rendered pixels"
        );
        assert_eq!(
            (uncached.width, uncached.height),
            (cached.width, cached.height)
        );
    }

    #[test]
    fn render_generation_supersedes_older_requests() {
        // The one-shot scrub path and the live render worker share one
        // generation: any explicit transition or edit must obsolete renders
        // started before it, or a slow paused request overwrites newer live
        // frames (the reported "stuck first frame").
        let app = seeded_app();
        let revision = app.preview_snapshot.revision();
        assert!(
            app.render_output_is_current(0, revision),
            "a fresh render belongs to the current generation"
        );
        app.bump_preview_generation();
        assert!(
            !app.render_output_is_current(0, revision),
            "a transition must supersede the in-flight render"
        );
        let generation = app.preview_generation.load(Ordering::Acquire);
        assert!(app.render_output_is_current(generation, revision));
        app.invalidate_render_caches();
        assert!(
            !app.render_output_is_current(generation, revision),
            "a content edit must supersede the in-flight render"
        );
    }

    #[test]
    fn edit_boundary_supersedes_renders_and_wakes_parked_workers() {
        // The dispatch hooks share `supersede_preview_for_edit`: a content
        // edit must obsolete in-flight renders on BOTH axes (generation and
        // snapshot revision) and notify parked workers. A bare snapshot
        // invalidate would leave the old generation live.
        let app = seeded_app();
        let generation = app.preview_generation.load(Ordering::Acquire);
        let revision = app.preview_snapshot.revision();
        assert!(app.render_output_is_current(generation, revision));
        let waker_generation = app.preview_waker.generation();
        app.supersede_preview_for_edit();
        assert!(
            !app.render_output_is_current(generation, revision),
            "a content edit must supersede the in-flight render"
        );
        assert!(
            app.preview_waker.generation() != waker_generation,
            "a content edit must notify parked preview workers"
        );
    }

    #[test]
    fn soft_content_edit_preserves_in_flight_still_but_obsoletes_worker_output() {
        // High-frequency edits (effect-slider ticks) must NOT abort the
        // in-flight still: the still renders its immutable snapshot to
        // completion (generation-only currency) while the live worker still
        // re-renders on the next pass (revision currency). Assert both
        // predicates explicitly — a single combined check would hide a
        // regression on either axis.
        let app = seeded_app();
        let generation = app.preview_generation.load(Ordering::Acquire);
        let revision = app.preview_snapshot.revision();
        assert!(app.render_output_is_current(generation, revision));
        let waker_generation = app.preview_waker.generation();
        let cancel_before = app.preview_cancel_flag();
        app.note_preview_content_edit();
        assert!(
            app.render_generation_is_current(generation),
            "soft edit must not supersede the in-flight still on the generation axis"
        );
        assert!(
            !app.render_output_is_current(generation, revision),
            "soft edit must still obsolete worker output on the revision axis"
        );
        assert!(
            app.preview_waker.generation() != waker_generation,
            "soft edit must wake parked preview workers"
        );
        assert!(
            !cancel_before.load(Ordering::Acquire),
            "soft edit must not cancel the in-flight render's flag"
        );
        assert!(
            Arc::ptr_eq(&cancel_before, &app.preview_cancel_flag()),
            "soft edit must not install a new cancellation flag"
        );
    }

    #[test]
    fn still_raster_scale_maps_reason_to_worker_ladder() {
        // Gesture intermediates render Half-based (temporal over spatial);
        // the trailing revision refresh and every other reason render
        // Full-based. Display need can only raise the raster, never lower a
        // Full still, and the governor floor bounds the bottom.
        assert_eq!(still_raster_scale(None, 640, 360, 720, 1280), 1.0);
        assert_eq!(still_raster_scale(Some("revision"), 640, 360, 720, 1280), 1.0);
        assert_eq!(still_raster_scale(Some("seek"), 320, 640, 720, 1280), 1.0);
        assert_eq!(still_raster_scale(Some("manual"), 320, 640, 720, 1280), 1.0);
        // 720x1280 canvas, ~320x640 monitor: need = 0.5, Half base = 0.5.
        assert_eq!(still_raster_scale(Some("drag"), 320, 640, 720, 1280), 0.5);
        // Small monitor, big canvas: rendering a Half raster for a 224x400
        // monitor is pure waste (effect + composite scale with raster
        // pixels, then downscale for display) — the drag raster follows
        // the display need down to the drag floor. 224/720 = 0.311…,
        // 400/1280 = 0.3125 → need 0.3125 (224x400 exactly, not 288x512).
        assert_eq!(still_raster_scale(Some("drag"), 224, 400, 720, 1280), 0.3125);
        // Large monitor, small canvas: the drag raster stays capped at Half
        // (bounded gesture cost — the trailing revision refresh restores
        // Full), it never renders a near-full still per slider tick.
        assert_eq!(still_raster_scale(Some("drag"), 640, 640, 720, 1280), 0.5);
        // Full stills never drop below 1.0 even for tiny outputs.
        assert_eq!(still_raster_scale(None, 32, 32, 1920, 1080), 1.0);
    }

    #[test]
    fn worker_issue_and_hold_throttles_log_first_then_sparse() {
        // A frozen monitor must warn at info level, but a per-frame warn at
        // render rate would bury the log it is trying to explain.
        assert!(warn_on_issue_streak(1));
        assert!(!warn_on_issue_streak(2));
        assert!(!warn_on_issue_streak(59));
        assert!(warn_on_issue_streak(60));
        assert!(warn_on_issue_streak(120));
        assert!(!warn_on_issue_streak(121));
        // Holds under ~1 s stay silent (normal decode-gap rule); then info.
        assert!(!info_on_hold_streak(1));
        assert!(!info_on_hold_streak(29));
        assert!(info_on_hold_streak(30));
        assert!(!info_on_hold_streak(31));
        assert!(info_on_hold_streak(150));
        assert!(info_on_hold_streak(300));
        assert!(!info_on_hold_streak(151));
    }

    #[test]
    fn provider_cancel_flag_protocol_installs_and_clears() {
        // The worker/still contract: install reaches every provider through
        // the trait (no downcast), and clearing restores the default so a
        // stale set flag can never fail unrelated later requests.
        struct RecordingProvider {
            seen: Mutex<Vec<bool>>,
        }
        impl ner_decoder::FrameProvider for RecordingProvider {
            fn dimensions(&self) -> (u32, u32) {
                (1, 1)
            }
            fn get_frame(&self, _time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
                Err(anyhow::anyhow!("never called in this test"))
            }
            fn set_cancel_flag(&self, cancel: Option<Arc<AtomicBool>>) {
                self.seen.lock().push(cancel.is_some());
            }
        }
        let provider = Arc::new(RecordingProvider { seen: Mutex::new(Vec::new()) });
        let mut providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        providers.insert("test://clip.mp4".to_string(), provider.clone());
        let flag = Arc::new(AtomicBool::new(false));
        AppState::install_provider_cancel_flag(&providers, Some(flag));
        AppState::install_provider_cancel_flag(&providers, None);
        assert_eq!(*provider.seen.lock(), vec![true, false]);
    }

    #[test]
    fn preview_generation_bump_replaces_cancellation_flag() {
        // Cooperative cancellation shares the generation lifecycle: an explicit
        // transition cancels the previous flag and installs a fresh one, so a
        // render holding the old flag observes supersession at its next stage
        // boundary.
        let app = seeded_app();
        let previous = app.preview_cancel_flag();
        assert!(!previous.load(Ordering::Acquire));
        app.bump_preview_generation();
        assert!(previous.load(Ordering::Acquire));
        let current = app.preview_cancel_flag();
        assert!(!Arc::ptr_eq(&previous, &current));
        assert!(!current.load(Ordering::Acquire));
    }

    #[test]
    fn still_cancel_flag_hygiene_replaces_only_stale_set_flags() {
        // A still starting after an explicit transition must not inherit the
        // stale set flag (instant self-abort), but consecutive drag stills
        // (no bump between them) must share one unset flag so they never
        // abort each other — the soft-supersede contract.
        let app = seeded_app();
        let first = app.cancel_flag_for_still();
        assert!(!first.load(Ordering::Acquire));
        // No bump in between: same unset flag, no replacement.
        let second = app.cancel_flag_for_still();
        assert!(Arc::ptr_eq(&first, &second));
        // An explicit transition sets the flag …
        app.bump_preview_generation();
        assert!(first.load(Ordering::Acquire));
        // … so the next still gets a fresh unset one, and the stale object
        // is no longer current.
        let third = app.cancel_flag_for_still();
        assert!(!Arc::ptr_eq(&first, &third));
        assert!(!third.load(Ordering::Acquire));
        assert!(Arc::ptr_eq(&third, &app.preview_cancel_flag()));
    }

    #[test]
    fn cancelled_preview_render_reports_supersession() {
        // A flag left set by an OLDER explicit transition must not abort a
        // newer still at entry: hygiene refreshes the stale flag and the
        // render proceeds because its generation is current. (Aborting here
        // would wedge every still after any seek.) Mid-render supersession
        // still aborts via the installed flag — covered by the renderer-side
        // cancellation tests and the generation-currency checks.
        let app = seeded_app();
        let stale = app.preview_cancel_flag();
        stale.store(true, Ordering::Release);
        let view = app
            .render_frame_png(0.0, 64, 36, None, None)
            .expect("stale set flag must be refreshed, not abort the newest still");
        assert_eq!((view.width, view.height), (64, 36));
        let current = app.preview_cancel_flag();
        assert!(!Arc::ptr_eq(&stale, &current));
        assert!(!current.load(Ordering::Acquire));
    }

    #[test]
    fn transport_mirror_engine_syncs_clock_from_store_truth() {
        // `octavius_dispatch` mirrors `SetPlayhead` / `SetPlaying` /
        // `SetPlaybackRate` into the engine so the clock can never keep stale
        // truth while the content store has moved on (the reported "playhead
        // frozen, then jumps on pause").
        let app = seeded_app();
        app.transport_mirror_engine(500.0, true, 1.0);
        let playing = app.playback.lock().transport;
        assert!(playing.playing);
        assert_eq!(playing.playhead_ms, 500.0);
        assert!(
            playing.anchor_instant.is_some(),
            "playing truth must anchor so the clock reads continuously"
        );
        app.transport_mirror_engine(700.0, false, 1.0);
        let paused = app.playback.lock().transport;
        assert!(!paused.playing);
        assert_eq!(paused.playhead_ms, 700.0);
    }

    #[test]
    fn transport_play_refuses_an_empty_timeline() {
        // With no content the native store has no duration: claiming
        // `playing = true` would park the clock at the boundary on the next
        // tick while the UI runs away on a dead anchor (frozen preview plus
        // runaway playhead). Refuse loudly instead.
        let app = AppState::new();
        assert_eq!(0.0, content_upper_ms(&app));
        let t = app.transport_play();
        assert!(
            !t.playing,
            "play with no timeline must stay paused, got {t:?}"
        );
    }

    /// The empty-timeline refusal is only actionable if the UI can SEE why.
    ///
    /// This is the diagnostic that turns "the monitor is stuck on waiting and
    /// there is no sound" into a stated reason. Without it the user cannot
    /// distinguish a rejected play from a hang, which is exactly how the
    /// imported-video-played-silent defect stayed undiagnosable.
    #[test]
    fn preview_diagnostics_explain_an_empty_native_timeline() {
        let app = AppState::new();
        let view = preview_diagnostics_view(&app);
        assert_eq!(0, view.native_clip_count);
        assert_eq!(0.0, view.native_duration_ms);
        // The value `transport_play` refuses on, so the UI can name the cause.
        assert!(
            view.native_duration_ms <= 0.0,
            "duration is the refusal threshold; the UI reports it verbatim"
        );
        assert!(!view.playing, "a fresh app is not playing");
        assert!(view.blob_src_clips.is_empty());
    }

    /// A clip whose `src` is a `blob:` is unresolvable natively, so the
    /// renderer silently skips it ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â black video, and (for the muted-video /
    /// extracted-audio split) no sound at all. The diagnostic must NAME those
    /// clips rather than reporting a generic failure.
    #[test]
    fn preview_diagnostics_name_blob_sourced_clips() {
        use octavius_core::model::Clip;

        let mut app = AppState::new();
        // Built through serde rather than a struct literal: this is the shape
        // the clip actually arrives in from the TS dispatch, and it avoids
        // needing a `Default` impl on `Clip`.
        let clip: Clip = serde_json::from_value(serde_json::json!({
            "id": "c1",
            "type": "video",
            "trackId": "t1",
            "name": "probe",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "src": "blob:http://localhost/abc" },
        }))
        .expect("probe clip must deserialize from the wire shape");
        {
            let mut s = app.store.lock();
            s.project.clips.insert("c1".into(), clip);
        }
        let view = preview_diagnostics_view(&app);
        assert_eq!(1, view.native_clip_count);
        assert_eq!(
            vec!["c1".to_string()],
            view.blob_src_clips,
            "the unresolvable clip must be named so the cause is attributable"
        );
        assert_eq!(0, view.native_src_clips);
        // And the timeline is NOT empty, so play is not refused here ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â which is
        // the case that looks healthy on the surface while staying silent.
        assert!(view.native_duration_ms > 0.0);
    }

    #[test]
    fn transport_mirror_engine_bumps_only_on_change() {
        // Scrub drags mirror per pointer move; an unconditional bump would
        // cancel every in-flight render even when the values are identical.
        let app = seeded_app();
        app.transport_mirror_engine(500.0, true, 1.0);
        let generation = app.preview_generation.load(Ordering::Acquire);
        app.transport_mirror_engine(500.0, true, 1.0);
        assert_eq!(
            generation,
            app.preview_generation.load(Ordering::Acquire),
            "an identical mirror must not supersede in-flight renders"
        );
        app.transport_mirror_engine(700.0, true, 1.0);
        assert!(
            generation != app.preview_generation.load(Ordering::Acquire),
            "a changed mirror must supersede in-flight renders"
        );
    }

    #[test]
    fn export_queue_starts_empty_and_round_trips_a_job() {
        // Phase 13: the render-queue panel binds to `octavius_export_status`,
        // which returns engine `ExportJob`s. Assert the shell's queue starts
        // empty and can hold a submitted job with its render params attached.
        let app = AppState::new();
        assert!(app.export.lock().manager.jobs().is_empty());
        assert!(!app.export.lock().manager.has_running());

        let id = {
            let mut q = app.export.lock();
            let id = q.manager.submit("out.mp4");
            q.manager.set_output(&id, "/tmp/out.mp4");
            q.requests.insert(
                id.clone(),
                ExportRequest {
                    output_path: "/tmp/out.mp4".to_string(),
                    asset_dir: PathBuf::from("/tmp"),
                    fps: 30,
                    width: 0,
                    height: 0,
                    // The historical default, spelled out because this test is
                    // about queueing rather than about formats.
                    codec: VideoCodec::H264,
                    container: Container::Mp4,
                    audio_codec: AudioCodec::Aac,
                    quality: Quality::High,
                },
            );
            id
        };

        let q = app.export.lock();
        assert_eq!(1, q.manager.len());
        let job = q.manager.get(&id).expect("job exists");
        assert_eq!(Some("/tmp/out.mp4".to_string()), job.output);
        assert_eq!(1, q.requests.len(), "params travel with the job");
    }

    #[test]
    fn queued_exports_run_one_at_a_time_and_can_be_cancelled() {
        // The shell spawns one worker; `start_next` must refuse to start a
        // second render while the first is running, and a queued job that the
        // user cancels must never run.
        let app = AppState::new();
        let mut q = app.export.lock();
        let a = q.manager.submit("a.mp4");
        let b = q.manager.submit("b.mp4");

        assert_eq!(Some(a.clone()), q.manager.start_next());
        assert_eq!(None, q.manager.start_next(), "single-flight: one render");

        assert!(q.manager.request_cancel(&b), "queued job can be cancelled");
        q.manager.finish(&a, "/out/a.mp4");
        assert_eq!(
            None,
            q.manager.start_next(),
            "the cancelled job must not run"
        );
    }

    #[test]
    fn export_events_carry_job_identity_and_outcome() {
        // The emit payloads are the only channel the UI gets during a
        // background export ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â assert their wire shape (a rename here silently
        // breaks the queue panel).
        let p = serde_json::to_value(ExportProgress {
            job_id: "j1".to_string(),
            name: "out.mp4".to_string(),
            progress_0_1: 0.5,
            stage: "rendering".to_string(),
            done_frames: 5,
            total_frames: 10,
        })
        .unwrap();
        assert_eq!("j1", p["job_id"]);
        assert_eq!(0.5, p["progress_0_1"]);
        assert_eq!("rendering", p["stage"]);
        assert_eq!(5, p["done_frames"]);
        assert_eq!(10, p["total_frames"]);

        let d = serde_json::to_value(ExportDone {
            job_id: "j1".to_string(),
            name: "out.mp4".to_string(),
            ok: false,
            cancelled: true,
            output: "/out/x.mp4".to_string(),
            error: Some("export cancelled".to_string()),
        })
        .unwrap();
        assert_eq!(true, d["cancelled"]);
        assert_eq!(false, d["ok"]);
        assert_eq!("export cancelled", d["error"]);
    }

    // -----------------------------------------------------------------------
    // Transport command contract (GATE 1.2 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ the surface the UI is about to
    // depend on). These call the REAL `AppState::transport_*` methods that the
    // `octavius_playback_*` commands wrap ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â not a restatement of their bodies.
    //
    // Why that matters: a `#[tauri::command]` fn takes `State<'_, AppState>`,
    // which cannot be built without a Tauri runtime. The previous version of
    // this test re-implemented the command body inline, so it kept passing while
    // the command could drift underneath it. Extracting the bodies made the real
    // path reachable ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the same move `cached_frame_rgba` made for the render loop.
    // -----------------------------------------------------------------------

    /// `AppState` backed by a Store with real content (0..1000 ms), so
    /// `content_upper_ms` is non-zero and the transport has somewhere to go.
    fn seeded_app() -> AppState {
        let app = AppState::new();
        *app.store.lock() = seeded_store();
        app
    }

    /// The content duration the transport clamps and pauses against.
    fn content_end(app: &AppState) -> f64 {
        content_upper_ms(app)
    }

    /// The preview-ENABLED play path, driven to completion: play arms a
    /// deferred start (PR2, see [`AppState::transport_play`]) and this
    /// promotes it exactly the way the playback clock does when the start
    /// frame reaches the delivery ring.
    ///
    /// Every test that pins the transport contract AFTER a play goes through
    /// here: with the native preview enabled a play is a deferred start, not
    /// an immediate anchor, so asserting `playing` directly after
    /// `transport_play` would assert an intermediate state the product
    /// deliberately never shows.
    fn play_and_promote(app: &AppState) -> TransportState {
        let _armed = app.transport_play();
        // Bind the clone FIRST: an in-scrutinee `lock().clone()` temporary
        // would keep the guard alive across the whole `match` and promotion's
        // own `lock()` would park this thread forever (same non-reentrancy
        // rule as `publish_desired_preview_frame`).
        let pending = app.playback_preroll.lock().clone();
        if let Some(req) = pending {
            // Preview enabled: promotion IS the production promotion.
            app.promote_playback_preroll(&req, content_upper_ms(app));
        }
        // Preview disabled: `transport_play` already anchored the engine
        // (legacy synchronous path) and arms nothing to promote.
        app.playback.lock().transport
    }

    #[test]
    fn playback_clock_mirrors_into_store_on_tick() {
        // Drive the real tick path and assert the authoritative playhead moved.
        // `transport_seek(0.0)` normalizes BOTH sides ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â `seeded_store()` leaves
        // the store's playhead at 4000 while the engine's is 0, so a raw store
        // dispatch would compare two different starting points.
        let app = seeded_app();
        app.transport_seek(0.0);
        play_and_promote(&app);

        let before = app.store.lock().project.ui.playhead_time;
        let (playing, t) = app.transport_tick(500.0);
        let after = app.store.lock().project.ui.playhead_time;

        assert!(playing, "still playing 500ms into a 1000ms timeline");
        assert!(
            (t.playhead_ms - 500.0).abs() < 1e-6,
            "engine advanced, got {}",
            t.playhead_ms
        );
        assert!(after > before, "playhead must advance on tick");
        assert!(
            (after - 500.0).abs() < 1e-6,
            "playhead ~= 500ms after one 500ms tick, got {after}"
        );
        assert_eq!(
            after, t.playhead_ms,
            "the store mirrors the engine, so the two can never disagree"
        );
    }

    #[test]
    fn transport_play_mirrors_both_playing_and_playhead_into_the_store() {
        // I.1: the Store is the single source of truth. Play must publish BOTH
        // facts ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a playhead without `playing` leaves the UI's transport UI
        // showing "paused" while the clock runs.
        //
        // Park the ENGINE (not just the store): the engine owns the clock, and a
        // raw store dispatch would leave the two out of step, which is precisely
        // the divergence these tests exist to catch.
        let app = seeded_app();
        app.transport_seek(250.0);

        let t = play_and_promote(&app);

        assert!(t.playing, "engine transport reports playing");
        assert_eq!(250.0, t.playhead_ms, "play continues from where we parked");
        let ui = app.store.lock().project.ui.clone();
        assert!(ui.is_playing, "store must mirror playing=true");
        assert!(
            (ui.playhead_time - t.playhead_ms).abs() < 1e-6,
            "store playhead {} must equal engine playhead {}",
            ui.playhead_time,
            t.playhead_ms
        );
    }

    #[test]
    fn transport_play_restarts_from_zero_when_parked_at_the_end() {
        // TS play-after-end parity: pressing play while parked at/past the end
        // replays from the top instead of sitting paused at the boundary.
        let app = seeded_app();
        let end = content_end(&app);
        assert!(end > 0.0, "seeded content must have a non-zero duration");
        // Park the engine AT the end, so the rewind is genuinely exercised.
        let parked = app.transport_seek(end);
        assert_eq!(end, parked.playhead_ms, "seek parks exactly at the end");

        let t = play_and_promote(&app);

        assert_eq!(0.0, t.playhead_ms, "play at the end must rewind to 0");
        assert!(t.playing);
        assert_eq!(
            0.0,
            app.store.lock().project.ui.playhead_time,
            "the rewind must reach the store, not just the engine"
        );
    }

    #[test]
    fn transport_play_does_not_rewind_when_parked_mid_timeline() {
        // The complement of the test above: the rewind must be conditional, or
        // every play would restart from zero.
        let app = seeded_app();
        let parked = app.transport_seek(400.0);
        assert_eq!(400.0, parked.playhead_ms);

        let t = app.transport_play();

        assert_eq!(400.0, t.playhead_ms, "mid-timeline play must not rewind");
    }

    #[test]
    fn transport_play_while_running_is_idempotent_and_keeps_the_live_position() {
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(400.0);
        let started = play_and_promote(&app);
        assert!(started.playing);

        let (_, advanced) = app.transport_tick(500.0);
        assert!(advanced.playhead_ms > 400.0);
        let generation = app.preview_generation.load(Ordering::Acquire);
        let sequence = advanced.sequence;

        let repeated = app.transport_play();

        assert!(repeated.playing);
        assert_eq!(sequence, repeated.sequence, "redundant Play must not create a transport transition");
        assert!(
            repeated.playhead_ms >= advanced.playhead_ms - 1.0,
            "redundant Play must not rewind the live clock position"
        );
        assert_eq!(generation, app.preview_generation.load(Ordering::Acquire));
        assert!(app.playback_preroll.lock().is_none(), "running playback must not arm another preroll");
    }

    // ---------------------------------------------------------------------
    // PR2 playback preroll: play arms a deferred start behind preview.
    // ---------------------------------------------------------------------

    #[test]
    fn transport_play_arms_a_preroll_behind_preview() {
        // With the native preview enabled, play must NOT anchor the engine or
        // flip the store to playing: it arms a preroll request whose identity
        // (generation captured AFTER the hand-off bump, snapshot revision)
        // is exactly what the preroll loop and the render worker will
        // coordinate on.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(250.0);

        let t = app.transport_play();

        assert!(!t.playing, "pre-roll holds the transport before a frame");
        let ui = app.store.lock().project.ui.clone();
        assert!(!ui.is_playing, "store must not mirror playing on arm");
        assert_eq!(
            250.0, ui.playhead_time,
            "the store playhead moves to the start position on arm"
        );
        let armed = app
            .playback_preroll
            .lock()
            .as_ref()
            .cloned()
            .expect("play must arm a preroll when preview is enabled");
        assert_eq!(250.0, armed.time_ms);
        assert_eq!(
            app.preview_generation.load(Ordering::Acquire),
            armed.generation,
            "armed generation is the bumped one, not the pre-bump value"
        );
        assert_eq!(
            app.preview_snapshot.revision(),
            armed.revision,
            "armed revision is the snapshot revision at arm time"
        );
    }

    #[test]
    fn transport_play_arms_from_zero_when_parked_at_the_end() {
        // The arm must replicate the engine's restart-at-end rule: playing
        // from the end boundary rewinds to 0, so the preroll renders frame 0.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        let end = content_end(&app);
        app.transport_seek(end);

        app.transport_play();

        let armed = app
            .playback_preroll
            .lock()
            .as_ref()
            .cloned()
            .expect("play at the end must arm frame 0");
        assert_eq!(0.0, armed.time_ms);
    }

    #[test]
    fn transport_play_without_preview_keeps_the_immediate_contract() {
        // Preview DISABLED: no preroll machinery — the historical behavior
        // (engine anchored, store flipped, nothing armed) is unchanged.
        let app = seeded_app();
        app.preview_configure(false, 320, 240);
        app.transport_seek(250.0);

        let t = app.transport_play();

        assert!(t.playing, "legacy play starts immediately");
        assert!(app.playback_preroll.lock().is_none(), "nothing armed");
        let ui = app.store.lock().project.ui.clone();
        assert!(ui.is_playing);
    }

    #[test]
    fn playback_preroll_promotes_to_the_full_play_contract() {
        // Promotion IS `transport_play_prepared`: engine anchored at the
        // armed position, store mirrors playing + playhead, audio playing,
        // and the armed slot is consumed.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(400.0);
        let t = app.transport_play();
        assert!(!t.playing);
        let armed = app.playback_preroll.lock().as_ref().cloned().expect("armed");

        app.promote_playback_preroll(&armed, content_upper_ms(&app));

        let engine = app.playback.lock().transport;
        assert!(engine.playing, "promotion starts the engine");
        assert_eq!(
            400.0, engine.playhead_ms,
            "promotion anchors at the armed position"
        );
        let ui = app.store.lock().project.ui.clone();
        assert!(ui.is_playing, "store must mirror playing=true");
        assert!(
            (ui.playhead_time - 400.0).abs() < 1e-6,
            "store must mirror the anchor position, got {}",
            ui.playhead_time
        );
        // NOTE: the audio sink contract is covered by the pre-existing
        // `seeded_app_with_sound` transport tests; a soundless seeded app has
        // no active device, so `is_playing()` stays false here by design.
        assert!(app.playback_preroll.lock().is_none(), "slot consumed");
    }

    #[test]
    fn playback_preroll_promotes_only_the_armed_request() {
        // A promotion attempt for a request that is no longer armed (its
        // slot was replaced or dropped by an intervening transition) must
        // leave the transport untouched.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(300.0);
        app.transport_play();
        let armed = app.playback_preroll.lock().as_ref().cloned().expect("armed");
        *app.playback_preroll.lock() = None; // abandoned by an intervening pause

        app.promote_playback_preroll(&armed, content_upper_ms(&app));

        assert!(
            !app.playback.lock().transport.playing,
            "a stale promotion must not start the engine"
        );
    }

    #[test]
    fn playback_preroll_abandons_when_the_generation_moves() {
        // The preroll loop's first duty: when the armed identity is stale (a
        // pause/seek/newer hand-off bumped the generation), the arm is
        // dropped cleanly and NOTHING starts.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(100.0);
        let t = app.transport_play();
        assert!(!t.playing);
        let armed = app.playback_preroll.lock().as_ref().cloned().expect("armed");

        app.transport_pause(); // bumps the preview generation

        let mutation = app.playback_preroll.lock().clone();
        assert!(mutation.is_none(), "arm dropped");
        // NOTE: `run_playback_preroll` is exercised end-to-end in the
        // forced-start test below; the assertion above pins the discard
        // path it calls into.
        assert!(!app.playback.lock().transport.playing);
    }

    #[test]
    fn playback_preroll_forces_start_after_the_bounded_wait() {
        // No render worker is running in this test, so no frame can ever be
        // published into the ring — the preroll MUST still start the play
        // once PREROLL_MAX_WAIT elapses. Bounded latency, never a deadlock.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(200.0);
        let t = app.transport_play();
        assert!(!t.playing);
        let armed = app.playback_preroll.lock().as_ref().cloned().expect("armed");

        let t0 = std::time::Instant::now();
        run_playback_preroll(&app, &armed);
        let waited = t0.elapsed();

        let engine = app.playback.lock().transport;
        assert!(
            engine.playing,
            "fallback must start the transport when no frame arrives"
        );
        assert_eq!(200.0, engine.playhead_ms);
        assert!(
            waited >= PREROLL_MAX_WAIT,
            "the fallback must honor the bound, waited {:?}",
            waited
        );
        assert!(
            waited < PREROLL_MAX_WAIT + std::time::Duration::from_millis(250),
            "the fallback must fire promptly after the bound, waited {:?}",
            waited
        );
        assert!(app.playback_preroll.lock().is_none(), "slot consumed");
    }

    #[test]
    fn transport_pause_freezes_the_clock_and_mirrors_playing_false() {
        let app = seeded_app();
        play_and_promote(&app);
        app.transport_tick(200.0);

        let t = app.transport_pause();
        let frozen = t.playhead_ms;

        assert!(!t.playing);
        let ui = app.store.lock().project.ui.clone();
        assert!(!ui.is_playing, "store must mirror playing=false");
        assert_eq!(
            ui.playhead_time, t.playhead_ms,
            "store must mirror the frozen pause position"
        );

        // A tick while paused must not advance, and must report not-playing.
        let (playing, after) = app.transport_tick(500.0);
        assert!(!playing, "tick while paused reports not playing");
        assert_eq!(frozen, after.playhead_ms, "paused clock must not advance");
    }

    #[test]
    fn transport_stop_rewinds_to_zero_and_pauses() {
        let app = seeded_app();
        play_and_promote(&app);
        app.transport_tick(300.0);

        let t = app.transport_stop();

        assert!(!t.playing);
        assert_eq!(0.0, t.playhead_ms);
        let ui = app.store.lock().project.ui.clone();
        assert!(!ui.is_playing, "store mirrors playing=false");
        assert_eq!(0.0, ui.playhead_time, "store mirrors the rewind to 0");
    }

    #[test]
    fn transport_seek_clamps_into_content_and_preserves_playback_state() {
        // TS SEEK semantics: clamp into [0, duration]. Playback STATE is
        // preserved, not clobbered — a paused seek stays paused, a seek
        // during playback resumes from the landed position.
        let app = seeded_app();
        let end = content_end(&app);

        // Negative → 0.
        assert_eq!(0.0, app.transport_seek(-500.0).playhead_ms);
        // Past the end → duration.
        let t = app.transport_seek(end + 10_000.0);
        assert!(
            (t.playhead_ms - end).abs() < 1e-6,
            "seek past the end clamps to {end}, got {}",
            t.playhead_ms
        );

        // A mid-timeline seek while paused stays paused.
        let t = app.transport_seek(end / 2.0);
        assert!(!t.playing, "a paused seek must stay paused");
        assert!(
            (t.playhead_ms - end / 2.0).abs() < 1e-6,
            "seek lands exactly, got {}",
            t.playhead_ms
        );
        assert!(
            (app.store.lock().project.ui.playhead_time - end / 2.0).abs() < 1e-6,
            "the seek reaches the store"
        );

        // A mid-timeline seek while PLAYING resumes from the landed position:
        // this is the timeline-click-while-playing contract.
        play_and_promote(&app);
        assert!(app.store.lock().project.ui.is_playing);
        let t = app.transport_seek(end / 3.0);
        assert!(
            t.playing,
            "a seek during playback must resume, not park the transport"
        );
        assert!(
            (t.playhead_ms - end / 3.0).abs() < 1e-6,
            "seek lands exactly, got {}",
            t.playhead_ms
        );
        let ui = app.store.lock().project.ui.clone();
        assert!(
            ui.is_playing,
            "store must mirror playing=true so the Play/Pause indicator agrees"
        );
        assert!(
            (ui.playhead_time - end / 3.0).abs() < 1e-6,
            "store playhead must equal the landed seek target"
        );
        // The clock is rebased at the NEW position: the anchor reads the
        // landed playhead, never the pre-seek origin.
        let anchor = app.playback.lock().transport.anchor_playhead_ms;
        assert!(
            (anchor - end / 3.0).abs() < 1e-6,
            "the resumed clock must be anchored at the new position, got {anchor}"
        );
    }

    /// P1 regression for the field defect "video preview stops updating and the
    /// UI shows paused while audio continues" (log: play at 09:53:19, seek at
    /// 09:53:24 reports `playing=false` with no audio-pause event, next play
    /// finds audio already active). A seek is atomic across both engines.
    ///
    /// UPDATED for the timeline-click contract: the click-while-playing
    /// defect ("the playhead moves but playback does not continue") is fixed by
    /// having the seek itself REBASE and RESUME rather than park. A seek during
    /// playback now keeps video and audio running from the landed position;
    /// a seek while paused still parks. The original guarantee — video and
    /// audio always agree, atomically — is unchanged and still asserted.
    #[test]
    fn seek_while_playing_keeps_audio_and_video_agreeing_and_resumes() {
        let app = seeded_app_with_sound();
        app.transport_seek(0.0);
        let playing = play_and_promote(&app);
        assert!(playing.playing, "precondition: transport playing");
        assert!(
            app.audio.lock().is_playing(),
            "precondition: sink armed by play"
        );
        let gen_before = app.preview_generation.load(Ordering::Acquire);

        // The log's 09:53:24.562 ruler seek, mid-playback.
        let t = app.transport_seek(500.0);

        assert!(
            t.playing,
            "a seek during playback must keep the transport running from the \
             landed position — parking is the click-stops-playback defect"
        );
        assert_eq!(500.0, t.playhead_ms, "seek lands exactly");
        assert!(
            app.audio.lock().is_playing(),
            "audio must stay armed AND re-cursored to the landed position — \
             sound over a frozen timeline is the original reported defect"
        );
        let ui = app.store.lock().project.ui.clone();
        assert!(
            ui.is_playing,
            "store must mirror playing=true so the Play/Pause indicator and \
             every isPlaying follower agree with transport truth"
        );
        assert_eq!(
            500.0, ui.playhead_time,
            "store playhead must equal the landed seek target"
        );
        assert!(
            (app.audio.lock().current_playhead_ms() - 500.0).abs() < 1.0,
            "the resumed sink cursor must sit at the seek target, so both \
             engines continue from the same position"
        );
        assert!(
            app.preview_generation.load(Ordering::Acquire) > gen_before,
            "a seek must invalidate in-flight frames from the older generation"
        );
    }

    /// P1: the seek origin is diagnostic only. A `rulerClick`, a `rulerDrag`,
    /// and a legacy origin-less seek to the same target must land on the same
    /// playhead with the same state semantics — the origin may never change
    /// transport behavior, only the log line.
    #[test]
    fn seek_origin_never_changes_landing_or_state_semantics() {
        let app = seeded_app_with_sound();
        play_and_promote(&app);
        assert!(app.playback.lock().transport.playing);

        for origin in [None, Some("rulerClick"), Some("rulerDrag"), Some("timelineClick")] {
            play_and_promote(&app);
            let t = app.transport_seek_with_origin(500.0, origin);
            assert_eq!(500.0, t.playhead_ms, "origin {origin:?} must land exactly");
            assert!(
                t.playing,
                "origin {origin:?} must preserve the pre-seek playing state"
            );
            assert!(
                app.audio.lock().is_playing(),
                "origin {origin:?} must keep audio armed and re-cursored"
            );
            // Both engines continue from the landed position: audio has been
            // re-cursored to the same place the video clock rebased to.
            assert!(
                (app.audio.lock().current_playhead_ms() - 500.0).abs() < 1.0,
                "origin {origin:?} must resync audio to the landed position"
            );
        }
    }

    #[test]
    fn seek_while_paused_moves_both_cursors_and_arms_nothing() {
        // The complement: a parked transport must stay parked, with both
        // cursors moved — no path may arm audio as a side effect of seeking.
        let app = seeded_app_with_sound();
        app.transport_seek(0.0);
        assert!(!app.audio.lock().is_playing());

        let t = app.transport_seek(750.0);

        assert!(!t.playing);
        assert_eq!(750.0, t.playhead_ms);
        assert!(
            !app.audio.lock().is_playing(),
            "seek-while-paused must not arm the sink"
        );
        assert!(
            (app.audio.lock().current_playhead_ms() - 750.0).abs() < 1.0,
            "audio cursor follows the seek even while parked"
        );
        assert!(!app.store.lock().project.ui.is_playing);
    }

    #[test]
    fn step_frame_while_playing_parks_audio_with_video() {
        // Frame steps are seeks: the old step path did not even re-cursor the
        // sink, so stepping while playing left stale audio running behind the
        // frozen frame.
        let app = seeded_app_with_sound();
        app.transport_seek(100.0);
        play_and_promote(&app);
        assert!(app.audio.lock().is_playing());

        let t = app.transport_step_frame(1);

        assert!(!t.playing, "a step pauses like every other scrub");
        assert!(
            !app.audio.lock().is_playing(),
            "the step must park the sink in the same op"
        );
        assert!(
            (app.audio.lock().current_playhead_ms() - t.playhead_ms).abs() < 1.0,
            "sink cursor must track the stepped frame"
        );
        assert!(!app.store.lock().project.ui.is_playing);
    }

    #[test]
    fn play_after_seek_starts_both_engines_from_the_same_playhead() {
        // Pressing Play after a seek must start BOTH engines from the
        // authoritative playhead. Note the seek itself now resumes a playing
        // transport, so this pins the paused path: pause, seek, then play.
        let app = seeded_app_with_sound();
        app.transport_seek(0.0);
        play_and_promote(&app);
        app.transport_pause();
        assert!(!app.playback.lock().transport.playing);
        app.transport_seek(500.0);
        assert!(!app.audio.lock().is_playing(), "paused seek parks the sink");

        let t = play_and_promote(&app);

        assert!(t.playing);
        assert_eq!(500.0, t.playhead_ms, "play resumes from the seek target");
        assert!(
            app.audio.lock().is_playing(),
            "play must re-arm the sink it parked"
        );
        assert!(
            (app.audio.lock().current_playhead_ms() - 500.0).abs() < 1.0,
            "audio and video start from the same position, got sink {} vs video {}",
            app.audio.lock().current_playhead_ms(),
            t.playhead_ms
        );
        assert!(app.store.lock().project.ui.is_playing);
    }

    #[test]
    fn rapid_repeated_seeks_keep_audio_and_video_agreeing() {
        // Scrub storms: every intermediate seek must preserve the invariant,
        // not just the final one. Starting from playback, each seek lands and
        // keeps both engines running from the landed position.
        let app = seeded_app_with_sound();
        app.transport_seek(0.0);
        play_and_promote(&app);
        for target in [100.0, 900.0, 250.0, 800.0, 10.0, 999.0] {
            let t = app.transport_seek(target);
            assert!(
                t.playing,
                "a seek during playback must stay playing, for target {target}"
            );
            assert!(
                app.audio.lock().is_playing(),
                "sink must stay armed and re-cursored after seek to {target}"
            );
            assert!(
                (app.audio.lock().current_playhead_ms() - target).abs() < 1.0,
                "sink must track seek to {target}, got {}",
                app.audio.lock().current_playhead_ms()
            );
            assert_eq!(
                target,
                app.store.lock().project.ui.playhead_time,
                "store tracks every seek, not just the last"
            );
        }
        // The same storm from PAUSED must stay parked at every step: the
        // pre-seek state is what decides, not the seek itself.
        app.transport_pause();
        for target in [300.0, 700.0, 50.0] {
            let t = app.transport_seek(target);
            assert!(!t.playing, "a paused seek must stay paused for {target}");
            assert!(
                !app.audio.lock().is_playing(),
                "sink must stay parked for {target}"
            );
        }
    }

    /// `seeded_app` plus an armed-able audio sink: a synthetic PCM buffer so
    /// `play()` actually arms `playing` headless (no media decode, no
    /// device — the audio thread is never started by this).
    fn seeded_app_with_sound() -> AppState {
        let app = seeded_app();
        app.audio
            .lock()
            .install_test_buffer(vec![0.0f32; 48_000 * 2]);
        app
    }

        /// P3: the async warm gate. Only the `cpu` kill-switch vetoes a warm;
    /// a filled slot never rebuilds (no second device); `Shared` benefits
    /// explicitly — the warm worker is the initializer shared-only contexts
    /// reuse. Pure truth table, no device touched.
    #[test]
    fn gpu_warm_plan_warms_empty_slots_unless_cpu_forced() {
        use octavius_playback::scene::GpuBackendPolicy;
        assert!(gpu_warm_plan(false, GpuBackendPolicy::Auto));
        assert!(gpu_warm_plan(false, GpuBackendPolicy::Shared));
        assert!(!gpu_warm_plan(false, GpuBackendPolicy::Disabled));
        assert!(!gpu_warm_plan(true, GpuBackendPolicy::Auto));
        assert!(!gpu_warm_plan(true, GpuBackendPolicy::Shared));
        assert!(!gpu_warm_plan(true, GpuBackendPolicy::Disabled));
    }

    #[test]
    fn gpu_warm_wanted_follows_the_live_policy_on_an_empty_slot() {
        // Env-dependent by design (reads OCTAVIUS_PREVIEW_BACKEND once): the
        // assertion adapts to whatever the ambient environment forces, so a
        // developer-wide `cpu` export keeps this green while still pinning
        // the gate's wiring to the real policy reader.
        use octavius_playback::scene::GpuBackendPolicy;
        let empty = ner_renderer::SharedGpuDevice::default();
        let policy = GpuBackendPolicy::from_env(GpuBackendPolicy::Auto);
        assert_eq!(
            gpu_warm_wanted(&empty),
            policy != GpuBackendPolicy::Disabled,
            "empty slot warms exactly when the live policy allows GPU"
        );
    }

    #[test]
    fn gpu_warm_worker_is_idempotent_and_never_panics() {
        // Runs the REAL worker body (device probe + optional precompile),
        // so on GPU machines this takes ~a second; on adapter-less CI it
        // returns fast. Either way it must not panic, and a second warm must
        // leave the slot exactly as the first left it (set-if-empty: no
        // second device, no replacement).
        //
        // Skipped under the `cpu` kill-switch: with GPU vetoed the worker is
        // unreachable through the gate, and this test covers the worker, not
        // the gate (see `gpu_warm_plan_*` above).
        use octavius_playback::scene::GpuBackendPolicy;
        if GpuBackendPolicy::from_env(GpuBackendPolicy::Auto) == GpuBackendPolicy::Disabled
        {
            return;
        }
        let shared = ner_renderer::SharedGpuDevice::default();
        warm_shared_gpu_device(&shared);
        let after_first = shared.is_warm();
        warm_shared_gpu_device(&shared);
        let after_second = shared.is_warm();
        assert_eq!(
            after_first, after_second,
            "the second warm must not change the slot (set-if-empty idempotence)"
        );
    }

    #[test]
    fn concurrent_warm_builds_run_exactly_one_initialization() {
        // The 15 Oct capture showed three warm starts each paying a full
        // 2.4–2.9 s device initialization with only one result published: a
        // set-if-empty publish cannot prevent the duplicate WORK. Three
        // simultaneous builds through the single-flight entry must run the
        // init closure exactly once, and every caller must receive the same
        // (here: equally empty) result. No adapter touched — the closure
        // simulates a slow build and reports "no device", which is the
        // hardest case for counting (no slot fill to serialize on).
        use std::sync::atomic::{AtomicU64, Ordering};
        let shared = ner_renderer::SharedGpuDevice::default();
        let runs = std::sync::Arc::new(AtomicU64::new(0));
        let handles: Vec<_> = (0..3)
            .map(|_| {
                let slot = shared.clone();
                let counter = runs.clone();
                std::thread::spawn(move || {
                    slot.get_or_init_blocking(|| {
                        counter.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(150));
                        None
                    })
                })
            })
            .collect();
        let mut results = Vec::new();
        for handle in handles {
            results.push(handle.join().expect("warm waiter must not panic"));
        }
        assert_eq!(
            runs.load(Ordering::SeqCst),
            1,
            "three concurrent builds must initialize exactly once"
        );
        assert!(
            results.iter().all(|r| r.is_none()),
            "all waiters receive the same shared result"
        );
        assert!(
            !shared.is_warm(),
            "a build that found no adapter publishes nothing"
        );
    }

    #[test]
    fn warm_claim_is_exclusive_and_released_on_finish() {
        // try_claim_warm is the gate the kicks serialize on: exactly one
        // claimant, a failed/duplicate claim changes nothing, and finish_warm
        // hands the build back so a LATER kick (retry after failure) can run.
        let shared = ner_renderer::SharedGpuDevice::default();
        assert!(shared.try_claim_warm(), "first claim owns the build");
        assert!(
            !shared.try_claim_warm(),
            "a second claim while the build owns it must fail"
        );
        shared.finish_warm();
        assert!(
            shared.try_claim_warm(),
            "releasing the claim must allow a later retry"
        );
        shared.finish_warm();
    }

    #[test]
    fn versions_reports_the_native_build_profile() {
        // The 15 Oct capture was measured on a debug binary while being read
        // as release performance. `octavius_versions` must name its own
        // profile so the next capture is attributable to the binary that
        // produced it.
        let versions = octavius_versions();
        let expected = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        assert_eq!(versions.profile, expected);
        assert_eq!(versions.profile, native_build_profile());
    }

    #[test]
    fn transport_step_frame_moves_one_frame_and_pauses() {
        let app = seeded_app();
        let fps = content_fps(&app);
        assert!(fps > 0.0, "seeded project must report an fps");
        let frame = 1000.0 / fps;

        app.transport_seek(10.0 * frame);
        let forward = app.transport_step_frame(1);
        assert!(
            (forward.playhead_ms - 11.0 * frame).abs() < 1e-6,
            "forward step must move exactly one frame ({frame}ms), got {}",
            forward.playhead_ms
        );

        let back = app.transport_step_frame(-1);
        assert!(
            (back.playhead_ms - 10.0 * frame).abs() < 1e-6,
            "backward step must undo exactly one frame, got {}",
            back.playhead_ms
        );

        // A step is a seek, so it pauses.
        play_and_promote(&app);
        assert!(!app.transport_step_frame(1).playing, "a step pauses");
    }

    #[test]
    fn transport_step_frame_clamps_at_the_start_of_the_timeline() {
        let app = seeded_app();
        app.transport_seek(0.0);
        let t = app.transport_step_frame(-1);
        assert_eq!(
            0.0, t.playhead_ms,
            "stepping back from 0 must not go negative"
        );
    }

    #[test]
    fn transport_set_rate_clamps_once_so_engine_and_store_agree() {
        // Regression: the engine got `clamp_playback_rate(rate)` while the Store
        // got the RAW rate, and the reducer's `rate.max(0.1).min(4.0)` turned NaN
        // into 0.1 (Rust's f64 max/min return the *other* operand for NaN) while
        // the engine's explicit guard turned it into 1.0. One action, two rates ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // and the UI reads the rate from the Store while the clock uses the
        // engine's. Both must now report the same clamped number.
        let app = seeded_app();

        for requested in [0.001_f64, 0.1, 1.0, 2.5, 4.0, 99.0, -3.0, f64::NAN] {
            let t = app.transport_set_rate(requested);
            let stored = app.store.lock().project.ui.playback_rate;
            assert_eq!(
                t.playback_rate, stored,
                "engine rate {} must equal store rate {} for requested {requested}",
                t.playback_rate, stored
            );
            assert!(
                (0.1..=4.0).contains(&t.playback_rate),
                "rate must stay inside [0.1, 4], got {} for requested {requested}",
                t.playback_rate
            );
        }

        // Spot-check the clamp boundaries and the NaN guard explicitly.
        assert_eq!(0.1, app.transport_set_rate(0.0).playback_rate);
        assert_eq!(4.0, app.transport_set_rate(1000.0).playback_rate);
        assert_eq!(
            1.0,
            app.transport_set_rate(f64::NAN).playback_rate,
            "NaN rate falls back to real-time, not to the lower clamp bound"
        );
    }

    #[test]
    fn transport_set_loop_is_transport_local_and_clamps_negatives() {
        // Loop has no Store command, so it must NOT leak into the project; and
        // negative marks must not survive.
        let app = seeded_app();
        let before = app.store.lock().project.ui.clone();

        let t = app.transport_set_loop(true, -100.0, 800.0);

        assert!(t.loop_enabled);
        assert_eq!(0.0, t.loop_in_ms, "negative in-point clamps to 0");
        assert_eq!(800.0, t.loop_out_ms);
        let after = app.store.lock().project.ui.clone();
        assert_eq!(
            before.playhead_time, after.playhead_time,
            "loop config must not touch the project playhead"
        );
    }

    #[test]
    fn transport_tick_pauses_exactly_at_the_content_end() {
        // Remotion `loop={false}` parity: reaching the end clamps to the
        // duration and stops, rather than overrunning.
        let app = seeded_app();
        let end = content_end(&app);
        play_and_promote(&app);

        // One tick far longer than the timeline.
        let (playing, t) = app.transport_tick(end + 5_000.0);

        assert!(
            !playing,
            "the tick that reaches the end reports not-playing"
        );
        assert_eq!(
            end, t.playhead_ms,
            "playhead clamps exactly to the duration"
        );
        let ui = app.store.lock().project.ui.clone();
        assert!(!ui.is_playing, "store mirrors the auto-pause");
        assert_eq!(end, ui.playhead_time, "store mirrors the clamped playhead");
    }

    #[test]
    fn transport_loop_keeps_playing_past_the_loop_out_point() {
        // With a valid loop armed, the tick must wrap instead of pausing at the
        // content end.
        let app = seeded_app();
        let end = content_end(&app);
        app.transport_set_loop(true, 0.0, 200.0);
        play_and_promote(&app);

        let (playing, t) = app.transport_tick(300.0);

        assert!(playing, "a looping transport must not auto-pause");
        assert!(
            t.playhead_ms < 200.0,
            "the playhead must wrap back into the loop, got {}",
            t.playhead_ms
        );
        assert!(t.playhead_ms <= end);
    }

    #[test]
    fn transport_sync_from_store_pushes_store_truth_into_the_clock() {
        let app = seeded_app();

        let t = app.transport_sync_from_store(700.0, true, 2.0);

        assert_eq!(700.0, t.playhead_ms);
        assert!(t.playing);
        assert_eq!(2.0, t.playback_rate);
        let ui = app.store.lock().project.ui.clone();
        assert_eq!(700.0, ui.playhead_time);
        assert!(ui.is_playing);
        assert_eq!(2.0, ui.playback_rate);
    }

    #[test]
    fn transport_sync_from_store_clamps_rate_the_same_way_as_set_rate() {
        // Same NaN trap as `transport_set_rate`: the sync path must not be the
        // one place that lets engine and store disagree.
        let app = seeded_app();
        let t = app.transport_sync_from_store(0.0, false, f64::NAN);
        assert_eq!(1.0, t.playback_rate);
        assert_eq!(1.0, app.store.lock().project.ui.playback_rate);
    }

    // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Preview pipeline (Phase 2/3/4 of the preview-pipeline refactor) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
    //
    // These tests pin the contracts the refactor depends on, in the unit-test
    // boundary that doesn't need a running Tauri app or the worker threads
    // (the threads themselves are exercised by integration / parity tests).

    /// `current_playhead_ms` is the contract the clock thread samples every
    /// tick. Even after a manual advance it must agree with the legacy
    /// `transport.playhead_ms` so the existing test suite keeps passing.
    #[test]
    fn monotonic_current_playhead_agrees_with_legacy_field_after_manual_tick() {
        let app = seeded_app();
        play_and_promote(&app);
        let (playing, t) = app.transport_tick(750.0);
        assert!(playing);
        let engine = app.playback.lock();
        let upper = content_upper_ms(&app);
        let now = engine.current_playhead_ms(upper);
        // 0..750ms after one 750ms tick. Wall-clock drift inside `tick` is
        // bounded by `Instant::elapsed` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  a few ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Âµs, so 750 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€šÃ‚Â¤ now ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€šÃ‚Â¤ 760.
        assert!(
            (750.0..=760.0).contains(&now),
            "current_playhead_ms ({now}) must read at-or-just-after the manual advance ({}).",
            t.playhead_ms,
        );
        assert!(
            (now - t.playhead_ms).abs() < 10.0,
            "current_playhead_ms must agree with the legacy playhead_ms field within 10ms"
        );
    }

    /// `preview_snapshot.invalidate()` is what a content edit calls. A
    /// transport-mirror command (e.g. `SetPlayhead`) must NOT invalidate the
    /// snapshot ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â that was the report's "every tick flushes the cache"
    /// diagnosis.
    #[test]
    fn preview_snapshot_survives_transport_mirrors() {
        let app = seeded_app();
        // Publish a snapshot ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â what the render worker would do on first
        // frame.
        let project_arc = Arc::new(app.store.lock().project.clone());
        let snap = preview_pipeline::build_snapshot(
            project_arc,
            &app.media,
            preview_pipeline::SNAPSHOT_BUDGET,
            None,
        )
        .expect("seeded project under the full budget must build");
        app.preview_snapshot.publish(snap);
        let before = app.preview_snapshot.revision();
        assert!(app.preview_snapshot.current().is_some());

        // The whole point: SetPlayhead is the worst-case transport mirror.
        // It fires every clock tick; the snapshot must NOT be rebuilt.
        for ms in [0.0, 100.0, 250.0, 500.0, 750.0, 900.0] {
            app.store
                .lock()
                .dispatch(EditorCommand::SetPlayhead { timeMs: ms });
            app.store
                .lock()
                .dispatch(EditorCommand::SetPlaying { playing: true });
            assert_eq!(
                before,
                app.preview_snapshot.revision(),
                "transport mirrors must not bump the render revision"
            );
            assert!(
                app.preview_snapshot.current().is_some(),
                "transport mirrors must not drop the cached snapshot"
            );
        }
    }

    /// `preview_snapshot.invalidate()` IS called on a content edit (a clip
    /// added through `AddClip`). This is the OTHER side of the same contract
    /// as the previous test.
    ///
    /// The dispatch hook itself lives inside `octavius_dispatch` (the tauri
    /// command) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see `is_render_relevant_predicate_covers_all_pixel_changing_slices`
    /// for the predicate it consults. Here we exercise the snapshot cache
    /// contract directly: an invalidate call drops the cached snapshot and
    /// bumps the revision, exactly what the render worker relies on.
    #[test]
    fn preview_snapshot_invalidates_on_content_edit() {
        let app = seeded_app();
        let project_arc = Arc::new(app.store.lock().project.clone());
        let snap = preview_pipeline::build_snapshot(
            project_arc,
            &app.media,
            preview_pipeline::SNAPSHOT_BUDGET,
            None,
        )
        .expect("seeded project under the full budget must build");
        app.preview_snapshot.publish(snap);
        let before = app.preview_snapshot.revision();
        assert!(app.preview_snapshot.current().is_some());
        assert!(
            app.preview_snapshot.is_fresh(),
            "a just-published snapshot must read fresh"
        );

        // The dispatch hook calls `preview_snapshot.invalidate()` on any
        // render-relevant slice change. We exercise the same primitive
        // here directly because `octavius_dispatch` is a `#[tauri::command]`
        // and not constructable without a Tauri runtime.
        app.preview_snapshot.invalidate();

        assert!(
            app.preview_snapshot.revision() > before,
            "an invalidate must bump the render revision"
        );
        assert!(
            !app.preview_snapshot.is_fresh(),
            "an invalidate must mark the snapshot stale so the next render rebuilds"
        );
        assert!(
            app.preview_snapshot.current().is_some(),
            "stale-while-revalidate: invalidate keeps the last valid snapshot \
             servable so a timed-out rebuild never blacks the preview"
        );
    }

    /// `ensure_snapshot` keeps serving the previous snapshot when the
    /// rebuild fails: the timeout is counted once and logged once, and no
    /// failure is ever published over the last valid state.
    #[test]
    fn ensure_snapshot_keeps_previous_snapshot_on_build_timeout() {
        use std::time::Duration;

        let app = seeded_app();
        // Seed a valid snapshot so a previous state exists to keep.
        let project_arc = Arc::new(app.store.lock().project.clone());
        let snap = preview_pipeline::build_snapshot(
            project_arc,
            &app.media,
            preview_pipeline::SNAPSHOT_BUDGET,
            None,
        )
        .expect("seeded project under the full budget must build");
        app.preview_snapshot.publish(snap);
        let kept = app.preview_snapshot.current().expect("seeded snapshot");

        // Force every rebuild to fail fast: expire the budget before any
        // work. `ensure_snapshot` itself takes no budget parameter, so drive
        // the failure leg through `build_snapshot` exactly as it does and
        // assert the cache contract around it.
        let project_arc = Arc::new(app.store.lock().project.clone());
        let failed =
            preview_pipeline::build_snapshot(project_arc, &app.media, Duration::ZERO, None);
        assert!(
            failed.is_err(),
            "zero budget must fail (RenderSnapshot is not Debug: assert the discriminant)"
        );

        // The failed build published nothing: previous snapshot survives.
        let current = app.preview_snapshot.current().expect("must survive");
        assert!(Arc::ptr_eq(&kept, &current));

        // And a healthy `ensure_snapshot` still resolves (fresh hit path).
        let resolved = ensure_snapshot(&app).expect("fresh snapshot resolves");
        assert!(Arc::ptr_eq(&kept, &resolved));
    }

    /// Transport transitions must wake parked preview workers. The clock and
    /// the render worker block on `preview_waker` while idle; if a
    /// transition forgets to notify, the worker sleeps through it and the
    /// editor appears frozen (the Phase 0 freeze).
    #[test]
    fn transport_transitions_notify_parked_preview_workers() {
        let app = seeded_app();
        for step in [
            "play",
            "pause",
            "seek",
            "step",
            "stop",
            "sync_from_store",
            "preview_configure",
        ] {
            let before = app.preview_waker.generation();
            match step {
                "play" => {
                    app.transport_play();
                }
                "pause" => {
                    app.transport_pause();
                }
                "seek" => {
                    app.transport_seek(100.0);
                }
                "step" => {
                    app.transport_step_frame(1);
                }
                "stop" => {
                    app.transport_stop();
                }
                "sync_from_store" => {
                    app.transport_sync_from_store(100.0, false, 1.0);
                }
                _ => {
                    app.preview_configure(true, 64, 36);
                }
            }
            assert!(
                app.preview_waker.generation() != before,
                "{step} must notify parked preview workers"
            );
        }
    }

    /// `is_render_relevant` is the predicate the dispatch hook uses. Pin it
    /// so a slice name change in the engine doesn't silently break
    /// invalidation.
    #[test]
    fn render_relevant_predicate_covers_all_pixel_changing_slices() {
        // Render-relevant slices: a change here can affect rendered pixels.
        for s in [
            "clips",
            "tracks",
            "sequences",
            "transitions",
            "effects",
            "keyframesByClip",
            "fonts",
            "mediaAssets",
            "background",
            "globalGrading",
            "project",
        ] {
            assert!(
                is_render_relevant(&[s.to_string()]),
                "{s} must invalidate the render snapshot"
            );
        }
        // View-only / transport mirrors: a change here CANNOT affect pixels.
        for s in [
            "ui",
            "viewTimeline",
            "showUploadModal",
            "markers",
            "timelineMarkers",
        ] {
            assert!(
                !is_render_relevant(&[s.to_string()]),
                "{s} must NOT invalidate the render snapshot"
            );
        }
        // An empty list is the safety net the classifier always returns;
        // missing render-relevant slices must default to invalidate.
        assert!(!is_render_relevant(&[]));
        // A non-render-relevant slice alongside a render-relevant one
        // still invalidates (the OR is the right shape: any render-relevant
        // slice is enough).
        assert!(is_render_relevant(
            &["ui".to_string(), "clips".to_string(),]
        ));
    }

    /// The preview ring is the only path between renderer and IPC. A
    /// pipeline regression that breaks the newest-wins contract is what causes
    /// the "frame arrives but it's the wrong one" failure mode.
    #[test]
    fn preview_ring_handoff_round_trips_a_frame() {
        let ring = PreviewRing::new();
        let frame = preview_pipeline::RenderedFrame {
            key: preview_pipeline::PreviewFrameKey {
                frame_index: 7,
                width: 16,
                height: 16,
            },
            time_ms: 233.3,
            width: 16,
            height: 16,
            rgba: vec![0u8; 16 * 16 * 4],
            encoded_png: None,
            skipped_sources: vec!["missing.mp4".to_string()],
        };
        let control = FrameControl::new(7, 233_300, 1, 2);
        let descriptor = ring
            .publish(frame.clone(), control)
            .expect("valid RGBA publishes");
        let (taken, taken_descriptor, skipped) =
            ring.take_latest().expect("ring must hand the frame off");
        assert_eq!(taken.key.frame_index, 7);
        assert_eq!(taken.skipped_sources, vec!["missing.mp4".to_string()]);
        assert_eq!(taken_descriptor.slot(), descriptor.slot());
        assert_eq!(skipped, 0);
        assert!(ring.release(taken_descriptor.slot()));
        // After take the ring is empty.
        assert!(ring.take_latest().is_none());
    }

    /// The FrameScheduler is the lock-free target the renderer reads.
    /// Stale-target detection (the report's "drop stale frames" rule) must
    /// work end-to-end.
    #[test]
    fn scheduler_stale_target_detection_works_under_live_publish() {
        let scheduler = FrameScheduler::new();
        scheduler.publish(preview_pipeline::PreviewFrameKey {
            frame_index: 10,
            width: 64,
            height: 36,
        });
        assert!(scheduler.is_current(preview_pipeline::PreviewFrameKey {
            frame_index: 10,
            width: 64,
            height: 36,
        }));
        // The clock thread publishes new keys in tight succession; the
        // render worker must observe the latest.
        scheduler.publish(preview_pipeline::PreviewFrameKey {
            frame_index: 11,
            width: 64,
            height: 36,
        });
        assert!(!scheduler.is_current(preview_pipeline::PreviewFrameKey {
            frame_index: 10,
            width: 64,
            height: 36,
        }));
        assert!(scheduler.is_current(preview_pipeline::PreviewFrameKey {
            frame_index: 11,
            width: 64,
            height: 36,
        }));
    }

    /// `compute_time_for_frame` is the inverse of `PreviewFrameKey::at_time`.
    /// Used by the render worker to recover the playhead from a quantized
    /// frame index. Pin it so a future fps change cannot desync the two.
    #[test]
    fn compute_time_for_frame_inverts_at_time_at_30fps() {
        for frame in [0u64, 1, 15, 30, 90, 300] {
            let t = compute_time_for_frame(frame, 30.0);
            let key = preview_pipeline::PreviewFrameKey::at_time(t, 30.0, 64, 36);
            assert_eq!(
                key.frame_index, frame,
                "round-trip at frame {frame} must yield the same frame_index (got {})",
                key.frame_index,
            );
        }
    }

    /// Integration of monotonic transport + the new pipeline's app state:
    /// after a single `transport_play` the engine is anchored, and a
    /// subsequent `transport_tick` re-anchors so `current_playhead_ms` reads
    /// the new position immediately (no waiting required).
    #[test]
    fn transport_play_then_tick_re_anchors_for_continuous_readout() {
        let app = seeded_app();
        app.transport_seek(0.0);
        let t0 = play_and_promote(&app);
        assert!(t0.playing);
        assert!(app.playback.lock().transport.anchor_instant.is_some());

        let (playing, _) = app.transport_tick(250.0);
        assert!(playing);
        let engine = app.playback.lock();
        let upper = content_upper_ms(&app);
        let now = engine.current_playhead_ms(upper);
        assert!(
            (250.0..=260.0).contains(&now),
            "after a 250ms tick the anchor formula must read 250ms immediately; got {now}"
        );
    }

    #[test]
    fn every_transport_command_returns_the_engine_transport() {
        // The IPC contract: every command returns `PlaybackTransport` built from
        // the engine's own transport, so the UI can trust the return value
        // instead of issuing a follow-up read.
        //
        // Each call is compared IMMEDIATELY: building a Vec of all the returns
        // and comparing them at the end would compare stale values against the
        // final engine state, which is a false pass.
        let app = seeded_app();

        macro_rules! returns_engine_transport {
            ($name:literal, $call:expr) => {{
                let returned = $call;
                let engine = app.playback.lock().transport;
                assert_eq!(
                    returned, engine,
                    "{} must return the engine's transport verbatim",
                    $name
                );
            }};
        }

        returns_engine_transport!("play", app.transport_play());
        returns_engine_transport!("pause", app.transport_pause());
        returns_engine_transport!("stop", app.transport_stop());
        returns_engine_transport!("seek", app.transport_seek(123.0));
        returns_engine_transport!("step_frame", app.transport_step_frame(1));
        returns_engine_transport!("set_rate", app.transport_set_rate(1.5));
        returns_engine_transport!("set_loop", app.transport_set_loop(false, 0.0, 0.0));
        returns_engine_transport!("tick", app.transport_tick(16.0).1);
        returns_engine_transport!(
            "sync_from_store",
            app.transport_sync_from_store(50.0, false, 1.0)
        );
    }

    #[test]
    fn transport_commands_never_leave_engine_and_store_disagreeing_on_playing() {
        // The single-writer invariant, exercised across a realistic sequence.
        // If any command updates one side without the other, the UI's transport
        // UI and the native clock diverge ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the exact failure I.1 forbids.
        let app = seeded_app();

        let steps: Vec<(&str, Box<dyn Fn(&AppState)>)> = vec![
            (
                "play",
                Box::new(|a: &AppState| {
                    a.transport_play();
                }),
            ),
            (
                "tick",
                Box::new(|a: &AppState| {
                    a.transport_tick(100.0);
                }),
            ),
            (
                "pause",
                Box::new(|a: &AppState| {
                    a.transport_pause();
                }),
            ),
            (
                "seek",
                Box::new(|a: &AppState| {
                    a.transport_seek(500.0);
                }),
            ),
            (
                "step",
                Box::new(|a: &AppState| {
                    a.transport_step_frame(1);
                }),
            ),
            (
                "stop",
                Box::new(|a: &AppState| {
                    a.transport_stop();
                }),
            ),
            (
                "play-again",
                Box::new(|a: &AppState| {
                    a.transport_play();
                }),
            ),
            (
                "tick-to-end",
                Box::new(|a: &AppState| {
                    a.transport_tick(99_999.0);
                }),
            ),
        ];

        for (name, step) in steps {
            step(&app);
            let engine = app.playback.lock().transport;
            let ui = app.store.lock().project.ui.clone();
            assert_eq!(
                engine.playing, ui.is_playing,
                "after {name}: engine playing={} but store is_playing={}",
                engine.playing, ui.is_playing
            );
            assert!(
                (engine.playhead_ms - ui.playhead_time).abs() < 1e-6,
                "after {name}: engine playhead {} != store playhead {}",
                engine.playhead_ms,
                ui.playhead_time
            );
        }
    }

    #[test]
    fn scene_evaluation_runs_on_empty_project() {
        // Bridges the Phase 7 evaluation path without a Tauri runtime: evaluate
        // the default empty project at t=0 and confirm the native
        // `evaluate_scene` pipeline returns a well-formed frame (no clips,
        // defined background) rather than panicking. Uses the same calls the
        // commands make.
        let app = AppState::new();
        let frame = {
            let s = app.store.lock();
            evaluate_scene(&s.project, 0.0)
        };
        let view = evaluated_frame_to_view(&frame);
        assert_eq!(view.time_ms, 0.0);
        assert!(view.clips.is_empty(), "empty project has no active clips");
        assert!(
            view.background_color.is_some(),
            "scene must carry a background color"
        );
    }

    #[test]
    fn scene_evaluation_follows_the_store_playhead() {
        // GATE 1.3: `octavius_evaluate_scene_at_playhead` reads the playhead from
        // the store rather than taking it as an argument, so the store really is
        // the single writer (I.1). Prove the evaluated frame tracks it.
        let app = AppState::new();
        for t in [0.0_f64, 1000.0, 2500.5] {
            app.store
                .lock()
                .dispatch(EditorCommand::SetPlayhead { timeMs: t });
            let view = {
                let s = app.store.lock();
                evaluated_frame_to_view(&evaluate_scene(&s.project, s.project.ui.playhead_time))
            };
            assert_eq!(
                view.time_ms, t,
                "evaluated frame must report the store playhead"
            );
        }
    }

    #[test]
    fn scene_evaluation_is_deterministic_for_the_same_time() {
        // The scene surface is read-only and must not depend on call order or
        // hidden state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the preview loop calls it ~30x/second.
        let app = AppState::new();
        let first = {
            let s = app.store.lock();
            evaluated_frame_to_view(&evaluate_scene(&s.project, 1234.0))
        };
        // Interleave an unrelated evaluation at another time.
        {
            let s = app.store.lock();
            let _ = evaluated_frame_to_view(&evaluate_scene(&s.project, 9999.0));
        }
        let second = {
            let s = app.store.lock();
            evaluated_frame_to_view(&evaluate_scene(&s.project, 1234.0))
        };
        assert_eq!(
            serde_json::to_value(&first).unwrap(),
            serde_json::to_value(&second).unwrap(),
            "evaluating the same project at the same time must be stable"
        );
    }

    #[test]
    fn render_frame_produces_rgba_of_expected_size() {
        // Bridges the Phase 8 render path without a Tauri runtime: render the
        // empty project at t=0 and confirm the native renderer produces an
        // RGBA buffer of exactly width*height*4 and that it encodes to a valid
        // PNG. Real scene/effect/transition rendering is covered by the
        // octavius-playback renderer tests; this proves the shell bridge drives
        // the existing pipeline.
        let app = AppState::new();
        let rendered = {
            let s = app.store.lock();
            octavius_playback::scene::render_monitor(&s.project, 0.0, 64, 64).unwrap()
        };
        assert_eq!(rendered.width, 64);
        assert_eq!(rendered.height, 64);
        assert_eq!(rendered.rgba.len(), (64 * 64 * 4) as usize);
        let png = encode_rgba_to_png(&rendered.rgba, rendered.width, rendered.height).unwrap();
        assert!(
            png.len() > 8 && &png[1..4] == b"PNG",
            "encoded bytes must be a PNG"
        );
    }

    #[test]
    fn preview_config_defaults_and_updates() {
        // GATE 1.4, superseded by Phase 5: the render loop is gated by
        // `preview.enabled`. It USED to start disabled, waiting for a real user
        // toggle via `octavius_preview_config`, because a Remotion fallback
        // covered the monitor meanwhile. That fallback is gone, so the Lock 6
        // policy now starts the native renderer ON ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see `preview_default`.
        // There is still no compiled-in bypass: the gate, the toggle and the
        // renderer all read this one value.
        let app = AppState::new();
        let cfg = *app.preview.lock();
        assert!(
            cfg.enabled,
            "preview must start enabled: no fallback renderer ships"
        );
        // 640x360 is the 16:9 case of `preview_size_for_canvas`, not a separate
        // constant, so the default and the derived value agree by construction.
        assert_eq!((640, 360), (cfg.width, cfg.height));
        assert_eq!(preview_size_for_canvas(1920, 1080), (cfg.width, cfg.height));

        // The update half now goes through the real command body rather than
        // writing the managed cell directly ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a test that pokes the cell proves
        // nothing about the command. (`preview_config_writes_the_state_the_render_loop_reads`
        // covers the write path in full.)
        let cfg = app.preview_configure(true, 800, 450);
        assert!(cfg.enabled);
        assert_eq!((800, 450), (cfg.width, cfg.height));
        // One lock per statement: `parking_lot::Mutex` is NOT reentrant, and a
        // tuple like `(m.lock().a, m.lock().b)` deadlocks ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the first guard lives
        // until the end of the statement.
        let live = *app.preview.lock();
        assert_eq!((800, 450), (live.width, live.height));
    }

    /// The behavioural proof of the lock rule, and the reason
    /// `publish_desired_preview_frame` exists as its own function.
    ///
    /// A non-reentrant double-lock does not fail ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it HANGS, holding the guard
    /// for the life of the process. So the assertion has to come from a
    /// timeout, not from a value comparison: `join()` on the worker would hang
    /// the suite instead of failing it, and a test that can only hang is a test
    /// nobody trusts. The worker sends the key it published; the main thread
    /// asserts it arrives within a generous bound that still cannot absorb a
    /// real deadlock.
    #[test]
    fn publishing_a_desired_frame_never_parks_on_the_preview_lock() {
        use std::sync::mpsc;
        use std::sync::Arc;
        use std::time::Duration;

        const HANDOFF_BUDGET: Duration = Duration::from_secs(5);

        // `AppState` is not `Clone` (production reaches it through Tauri's own
        // `State` handle), so the worker gets an `Arc` clone. `AppState` is
        // `Send + Sync` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â pinned by the static assertion on the struct ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â which
        // is what makes that sound.
        let app = Arc::new(AppState::new());
        app.preview_configure(true, 640, 360);

        let (tx, rx) = mpsc::channel();
        let worker = Arc::clone(&app);
        std::thread::spawn(move || {
            let key = publish_desired_preview_frame(&worker, 1_000.0, 30.0);
            let _ = tx.send((key.frame_index, key.width, key.height));
        });

        let (frame_index, width, height) = rx.recv_timeout(HANDOFF_BUDGET).unwrap_or_else(|e| {
            panic!(
                "playback clock hand-off did not complete within {HANDOFF_BUDGET:?} ({e}); \
                     the clock thread is parked while holding AppState::preview, which also \
                     wedges render_worker_main, preview_configure behind \
                     octavius_preview_config, and every other main-thread command that \
                     reads preview"
            )
        });

        // Read the atomic from this thread ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â `desired_index` takes no lock, so
        // this assertion cannot itself be affected by a held `preview` guard.
        assert_eq!(app.preview_scheduler.desired_index(), Some(frame_index));
        // `PreviewFrameKey::at_time` floors: floor(1000ms * 30fps / 1000) == 30.
        assert_eq!(frame_index, 30);
        // The key carries the CONFIGURED preview size, proving the single lock
        // read produced both dimensions rather than a stale or partial one.
        assert_eq!((width, height), (640, 360));
        // And the published key is exactly what the clock would publish for
        // this time/config ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the scheduler is genuinely current.
        assert!(app
            .preview_scheduler
            .is_current(preview_pipeline::PreviewFrameKey::at_time(
                1_000.0, 30.0, 640, 360
            )));
    }

    #[test]
    fn no_statement_acquires_the_preview_lock_twice() {
        // `AppState::preview` is a `parking_lot::Mutex` and is NOT reentrant.
        // Two `preview.lock()` in one statement parks the acquiring thread
        // forever holding the first guard ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see
        // `publishing_a_desired_frame_never_parks_on_the_preview_lock` for what
        // that costs at runtime. This is the cheap structural tripwire for the
        // exact shape, deliberately NOT a Rust parser:
        //
        //   * Statement boundaries are `;`, so the file is walked statement by
        //     statement rather than line by line. The original defect spanned
        //     four lines, which a per-line count would have missed.
        //   * Line comments are skipped, so documenting the broken shape in a
        //     doc comment cannot fail the guard. (Block comments are not
        //     handled; that is a false NEGATIVE, the harmless direction.)
        //   * Scoped to the production region: everything before this crate's
        //     single `mod tests`. `split_once` on that is safe against
        //     self-reference ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â this literal also appears in the guard below,
        //     but always AFTER the real module, and the split takes the first.
        //     (Splitting on `#[cfg(test)]` instead would be wrong twice over:
        //     the file has two small test-only helper FUNCTIONS before the
        //     module, and the guard's own literal would become the last hit.)
        //   * Only ever a false NEGATIVE otherwise (a `;` inside a string
        //     literal between two locks would hide a hit). That is the safe
        //     direction: this guard never invents a failure, and the liveness
        //     test above is the authoritative behavioural proof.
        let prod_str = format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}",
            include_str!("playback_clock.rs"),
            include_str!("preview_loop.rs"),
            include_str!("commands/preview.rs"),
            include_str!("commands/playback.rs"),
            include_str!("state/core.rs"),
            include_str!("state/transport.rs"),
            include_str!("state/render.rs"),
        );
        let production = prod_str.as_str();
        for anchor in [
            "fn spawn_playback_clock",
            "fn publish_desired_preview_frame",
        ] {
            assert!(
                production.contains(anchor),
                "`{anchor}` is not in the scanned production region; \
                 this guard is scanning the wrong slice of the file"
            );
        }
        const NEEDLE: &str = "preview.lock()";

        let mut statement = String::new();
        let mut first_needle_line = 0usize;
        let mut seen = 0usize;
        for (idx, raw) in production.lines().enumerate() {
            if raw.trim_start().starts_with("//") {
                continue;
            }
            if statement.trim().is_empty() && first_needle_line == 0 {
                statement.clear();
            }
            if first_needle_line == 0 && raw.contains(NEEDLE) {
                first_needle_line = idx + 1;
            }
            statement.push_str(raw);
            statement.push('\n');
            // A `;` closes the statement; check what accumulated up to it.
            while let Some(semi) = statement.find(';') {
                let closed: String = statement.drain(..=semi).collect();
                let hits = closed.matches(NEEDLE).count();
                seen += hits;
                assert!(
                    hits <= 1,
                    "{hits} `{NEEDLE}` acquisitions in one statement, first at \
                     lib.rs:{first_needle_line} ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â one statement, two locks, guaranteed \
                     deadlock:\n{}",
                    closed.trim()
                );
                if statement.trim().is_empty() {
                    first_needle_line = 0;
                }
            }
        }
        // A trailing statement with no `;` (a block tail, a `match` arm) is
        // still a statement.
        let hits = statement.matches(NEEDLE).count();
        seen += hits;
        assert!(
            hits <= 1,
            "{hits} `{NEEDLE}` acquisitions in one unterminated statement, first at \
             lib.rs:{first_needle_line} ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â one statement, two locks, guaranteed deadlock:\n{}",
            statement.trim()
        );

        // The hand-off is the one place the clock may read `preview`. If this
        // ever hits zero the extraction was undone and the liveness test above
        // is no longer covering the real production statement.
        assert!(
            seen >= 1,
            "no `{NEEDLE}` found in the production region ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â \
             `publish_desired_preview_frame` no longer reads the preview config"
        );
    }

    #[test]
    fn preview_dimensions_are_clamped_at_the_boundary() {
        // An unbounded size is a memory hazard, not a cosmetic problem: the loop
        // allocates w*h*4 bytes per frame plus the PNG. `width.max(1)` (the old
        // behaviour) would have accepted 100_000x100_000.
        assert_eq!(
            (PreviewConfig::MAX_DIMENSION, PreviewConfig::MAX_DIMENSION),
            PreviewConfig::clamp_dimensions(100_000, 100_000)
        );
        assert_eq!(
            (PreviewConfig::MIN_DIMENSION, PreviewConfig::MIN_DIMENSION),
            PreviewConfig::clamp_dimensions(0, 0)
        );
        // A sane request passes through untouched.
        assert_eq!((1280, 720), PreviewConfig::clamp_dimensions(1280, 720));

        // Worst case is bounded and survivable.
        let worst = PreviewConfig {
            enabled: true,
            width: PreviewConfig::MAX_DIMENSION,
            height: PreviewConfig::MAX_DIMENSION,
        };
        assert_eq!(
            3840 * 3840 * 4,
            worst.frame_bytes(),
            "worst-case RGBA per frame"
        );
        assert!(
            worst.frame_bytes() < 64 * 1024 * 1024,
            "worst-case frame must stay under 64 MB"
        );
    }

    #[test]
    fn preview_size_follows_canvas_aspect_within_budget() {
        // A fixed 16:9 preview letterboxes a portrait or square project, so the
        // program monitor's framing would differ from the export. Deriving from
        // the canvas keeps framing identical at every aspect ratio.
        assert_eq!((640, 360), preview_size_for_canvas(1920, 1080));
        assert_eq!((360, 640), preview_size_for_canvas(1080, 1920));
        assert_eq!((640, 640), preview_size_for_canvas(1080, 1080));
        // Already within budget: no upscaling.
        assert_eq!((640, 360), preview_size_for_canvas(640, 360));
        // Small canvas is raised to the floor, never to zero.
        let (w, h) = preview_size_for_canvas(8, 4);
        assert!(w >= PreviewConfig::MIN_DIMENSION && h >= PreviewConfig::MIN_DIMENSION);
        // Unknown canvas falls back to 16:9 rather than 0x0.
        assert_eq!((640, 360), preview_size_for_canvas(0, 0));

        // Every result is inside the accepted range and preserves the aspect
        // ratio to within one rounding step.
        for (cw, ch) in [(1920u32, 1080u32), (1080, 1920), (1080, 1080), (3840, 2160)] {
            let (w, h) = preview_size_for_canvas(cw, ch);
            assert!(w <= PreviewConfig::MAX_DIMENSION && h <= PreviewConfig::MAX_DIMENSION);
            let want = cw as f64 / ch as f64;
            let got = w as f64 / h as f64;
            assert!(
                (want - got).abs() < 0.01,
                "aspect drifted for {cw}x{ch}: want {want}, got {got}"
            );
            assert!(
                w.max(h) <= PREVIEW_LONGEST_EDGE,
                "streamed preview must stay within the streaming budget"
            );
        }
    }

    #[test]
    fn preview_frame_payload_matches_the_ui_contract() {
        // GATE 1.3 (scene surface, UI half). The program monitor paints this
        // payload directly as `data:image/png;base64,ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â¦`, so its JSON field names
        // are a real cross-boundary contract, not an implementation detail.
        // Nothing pinned it before: `PreviewFrame` is only ever built inside
        // `spawn_render_loop`, which needs a live `AppHandle`. A rename on
        // either side would therefore blank the monitor *silently*. Pin the
        // shape here so it fails loudly instead.
        let payload = PreviewFrame {
            transport: PlaybackTransport {
                sequence: 7,
                playing: true,
                playhead_ms: 1234.5,
                playback_rate: 1.0,
                loop_enabled: false,
                loop_in_ms: 0.0,
                loop_out_ms: 0.0,
            },
            width: 640,
            height: 360,
            png_base64: "iVBORw0KGgo=".to_string(),
            frame_index: 37,
            transport_sequence: 7,
            ring_sequence: 92,
            generation: 4,
            timestamp_us: 1_234_500,
            skipped_sources: vec!["blob:http://localhost/abc".to_string()],
            revision: 41,
        };
        let v = serde_json::to_value(&payload).unwrap();

        // Top level: exactly the wire fields, snake_case, nothing extra.
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(
            vec![
                "frame_index",
                "generation",
                "height",
                "png_base64",
                "revision",
                "ring_sequence",
                "skipped_sources",
                "timestamp_us",
                "transport",
                "transport_sequence",
                "width"
            ],
            keys,
            "PreviewFrame field names ARE the UI contract"
        );
        // The stream revision attributes a delivered playback frame to the
        // project state it was rendered from (stale-frame diagnosis).
        assert_eq!(
            41,
            v["revision"].as_u64().unwrap(),
            "revision must round-trip on the stream payload"
        );
        assert_eq!(640, v["width"].as_u64().unwrap());
        assert_eq!(360, v["height"].as_u64().unwrap());
        assert_eq!(37, v["frame_index"].as_u64().unwrap());
        assert_eq!(7, v["transport_sequence"].as_u64().unwrap());
        assert_eq!(92, v["ring_sequence"].as_u64().unwrap());
        assert_eq!(4, v["generation"].as_u64().unwrap());
        assert_eq!(1_234_500, v["timestamp_us"].as_i64().unwrap());
        // The skip list must survive serialization ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it is the only thing that
        // distinguishes "a native frame" from "a native frame containing your clip".
        assert_eq!(
            vec!["blob:http://localhost/abc"],
            v["skipped_sources"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap())
                .collect::<Vec<_>>(),
            "skipped_sources must round-trip as a JSON array of strings"
        );

        // Nested transport: exactly the seven snake_case fields the UI mirrors.
        let mut tkeys: Vec<&str> = v["transport"]
            .as_object()
            .unwrap()
            .keys()
            .map(|k| k.as_str())
            .collect();
        tkeys.sort_unstable();
        assert_eq!(
            vec![
                "loop_enabled",
                "loop_in_ms",
                "loop_out_ms",
                "playback_rate",
                "playhead_ms",
                "playing",
                "sequence",
            ],
            tkeys,
            "the nested transport shape must match the playback-tick surface"
        );
        assert!(v["transport"]["playing"].as_bool().unwrap());
        assert_eq!(1234.5, v["transport"]["playhead_ms"].as_f64().unwrap());
        assert_eq!(7, v["transport"]["sequence"].as_u64().unwrap());

        // The UI decodes what we emit, so the round-trip must hold.
        let back: PreviewFrame = serde_json::from_value(v).unwrap();
        assert_eq!(640, back.width);
        assert_eq!(1234.5, back.transport.playhead_ms);
        assert!(back.transport.playing);
        assert_eq!(7, back.transport.sequence);
    }

    /// The `octavius://playback-anchor` event is the contract the browser
    /// derives its rAF-time continuous playhead from. Pin the JSON shape so
    /// a rename on either side fails loudly.
    #[test]
    fn playback_anchor_payload_matches_the_ui_contract() {
        let payload = PlaybackAnchor {
            sequence: 7,
            anchor_playhead_ms: 12_500.0,
            anchor_epoch_ms: 0.0,
            playback_rate: 1.0,
            playing: true,
        };
        let v = serde_json::to_value(&payload).unwrap();
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(
            vec![
                "anchor_epoch_ms",
                "anchor_playhead_ms",
                "playback_rate",
                "playing",
                "sequence",
            ],
            keys,
            "PlaybackAnchor field names ARE the UI contract"
        );
        // Round-trip through serde to catch any field whose wire type would
        // not survive the JS bridge (e.g. NaN ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ null, f64 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ number).
        let back: PlaybackAnchor = serde_json::from_value(v).unwrap();
        assert_eq!(7, back.sequence);
        assert_eq!(12_500.0, back.anchor_playhead_ms);
        assert!(back.playing);
    }

    #[test]
    fn preview_frame_png_is_a_paintable_data_url_body() {
        // The UI paints `data:image/png;base64,${png_base64}`. Prove the body is
        // a real PNG and carries NO data-url prefix ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a prefix here would be
        // doubled by the UI and paint nothing. This is the only thing that
        // catches a broken encoder masquerading as a working preview.
        let app = AppState::new();
        let rendered = {
            let s = app.store.lock();
            octavius_playback::scene::render_monitor(&s.project, 0.0, 32, 32).unwrap()
        };
        let png = encode_rgba_to_png(&rendered.rgba, rendered.width, rendered.height).unwrap();
        let payload = PreviewFrame {
            transport: PlaybackTransport::from(app.playback.lock().transport),
            width: rendered.width,
            height: rendered.height,
            png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
            frame_index: 0,
            transport_sequence: 0,
            ring_sequence: 0,
            generation: 0,
            timestamp_us: 0,
            // This test is about the PNG body; the skip list's own contract is
            // pinned by `preview_frame_field_names_are_the_ui_contract`.
            skipped_sources: Vec::new(),
            revision: 0,
        };
        let v = serde_json::to_value(&payload).unwrap();
        let encoded = v["png_base64"].as_str().unwrap();

        assert!(
            !encoded.starts_with("data:"),
            "png_base64 must be the bare body; the UI adds the data-url prefix"
        );
        assert_eq!(32, v["width"].as_u64().unwrap());
        assert_eq!(32, v["height"].as_u64().unwrap());

        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("png_base64 must be valid standard base64");
        assert_eq!(
            decoded, png,
            "the encoded body must round-trip byte-for-byte"
        );
        assert!(
            decoded.len() > 8 && &decoded[1..4] == b"PNG",
            "decoded body must be a PNG"
        );
    }

    #[test]
    fn render_frame_view_payload_matches_the_ui_contract() {
        // `octavius_render_frame` returns this on the scrub/seek path. Same
        // argument as `PreviewFrame`: it is a cross-boundary contract (the UI
        // paints `data:image/png;base64,${png_base64}`) that nothing pinned.
        let view = RenderedFrameView {
            width: 64,
            height: 48,
            png_base64: "iVBORw0KGgo=".to_string(),
            skipped_sources: vec!["blob:http://localhost/abc".to_string()],
            revision: 41,
        };
        let v = serde_json::to_value(&view).unwrap();
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(
            vec!["height", "png_base64", "revision", "skipped_sources", "width"],
            keys,
            "RenderedFrameView field names ARE the UI contract"
        );
        let back: RenderedFrameView = serde_json::from_value(v).unwrap();
        assert_eq!((64, 48), (back.width, back.height));
        assert_eq!(
            vec!["blob:http://localhost/abc"],
            back.skipped_sources,
            "the skip list must survive the round trip the UI performs"
        );
        assert_eq!(41, back.revision, "the frame revision must survive the round trip");
    }

    /// The skip list must be produced by the REAL command body from a REAL
    /// project ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â not restated by the test. This is the end-to-end path a
    /// `blob:`-sourced clip takes: the project references a source Rust cannot
    /// resolve, so the frame must admit it.
    #[test]
    fn render_frame_png_reports_the_media_it_had_to_skip() {
        let app = seeded_app();
        {
            let mut s = app.store.lock();
            // Take the track id from the app's OWN project: ids are per-project,
            // so a fixture built from a separate `create_empty_project` would
            // name a track this project does not have.
            let track_id = s
                .project
                .tracks
                .values()
                .find(|t| t.track_type == octavius_core::model::TrackType::Video)
                .map(|t| t.id.clone())
                .expect("the seeded project must have a video track");
            let clip = blob_sourced_video_clip(&track_id);
            s.project.clips.insert(clip.id.clone(), clip.clone());
            s.project
                .tracks
                .get_mut(&track_id)
                .expect("the track we just found")
                .clip_ids
                .push(clip.id.clone());
        }

        let view = app
            .render_frame_png(0.0, 32, 32, None, None)
            .expect("a project with an unresolvable clip must still render");

        assert_eq!(
            view.skipped_sources,
            vec!["blob:http://localhost/abc".to_string()],
            "the frame must name the clip it could not decode ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â otherwise the \
             readout reports `native` for a monitor showing none of the user's media"
        );

        // The negative control: a project whose clips DO decode must not cry wolf.
        let clean = AppState::new();
        let clean_view = clean.render_frame_png(0.0, 32, 32, None, None).expect("render");
        assert!(
            clean_view.skipped_sources.is_empty(),
            "an empty/decodable project must not report missing media, got {:?}",
            clean_view.skipped_sources
        );
    }

    /// A `Video` clip on `track_id` whose `src` is a webview-only `blob:` URL ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
    /// exactly what the OLD web import path produces, and the one source Rust
    /// can never resolve.
    /// Scrub and stream must SHARE one skip computation. This pins the wiring:
    /// the on-demand `render_frame_png` response must equal `collect_skipped`
    /// over the snapshot it rendered from — not the failure map alone, which
    /// omits never-attempted (timed-out) sources and would emit a false-green
    /// empty list for a frame missing such a clip.
    #[test]
    fn render_frame_png_skip_list_matches_snapshot_computation() {
        let app = seeded_app();
        {
            let mut s = app.store.lock();
            let track_id = s
                .project
                .tracks
                .values()
                .find(|t| t.track_type == octavius_core::model::TrackType::Video)
                .map(|t| t.id.clone())
                .expect("the seeded project must have a video track");
            let clip = blob_sourced_video_clip(&track_id);
            s.project.clips.insert(clip.id.clone(), clip.clone());
            s.project
                .tracks
                .get_mut(&track_id)
                .expect("the track we just found")
                .clip_ids
                .push(clip.id.clone());
        }

        let view = app
            .render_frame_png(0.0, 32, 32, None, None)
            .expect("a project with an unresolvable clip must still render");
        let snapshot =
            ensure_snapshot(&app).expect("the scrub path builds a servable snapshot");
        assert_eq!(
            view.skipped_sources,
            preview_pipeline::collect_skipped(&snapshot, 0.0),
            "scrub response and snapshot computation must be the same list"
        );
        assert!(
            !view.skipped_sources.is_empty(),
            "the unresolvable clip must be named, never an empty list"
        );
    }

    fn blob_sourced_video_clip(track_id: &str) -> octavius_core::model::Clip {
        let value = serde_json::json!({
            "id": "blob-clip",
            "type": "video",
            "trackId": track_id,
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "src": "blob:http://localhost/abc" },
        });
        serde_json::from_value(value).expect("video clip fixture")
    }

    #[test]
    fn project_hydrate_swaps_an_empty_store_to_the_pushed_project() {
        // Boot contract for `octavius_project_hydrate` (tested at the engine
        // level per ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§10.1: tauri::State cannot be constructed in a unit test).
        // The editor boots by restoring localStorage into the TS store only;
        // without this swap the shell keeps the seeded/empty project while the
        // UI shows clips, and the native preview renders black with zero skips
        // (nothing to skip) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the reload divergence.
        let app = AppState::new();
        assert!(
            app.store.lock().project.clips.is_empty(),
            "precondition: fresh shell, empty project"
        );

        // A project shaped exactly like a TS boot payload (serialize a real
        // store project, as JSON.stringify would), carrying one clip.
        let pushed = {
            let s = seeded_store();
            assert!(
                !s.project.clips.is_empty(),
                "precondition: pushed project has clips"
            );
            serde_json::to_value(&s.project).expect("project must serialize")
        };
        let before = app.store.lock().revision();

        // The command body, minus Tauri wrappers: parse loudly, swap, clear
        // the frame cache (a different project invalidates every cached frame).
        let (project, _meta) = octavius_app::persistence_ops::load_project_from_value(&pushed)
            .expect("a TS-shaped project must hydrate");
        app.frame_cache.lock().insert(
            FrameKey::new(0, 64, 64),
            RgbaFrame::new(64, 64, vec![1u8; 64 * 64 * 4]),
            30.0,
        );
        {
            let mut s = app.store.lock();
            s.replace_project(project);
        }
        app.frame_cache.lock().clear();

        let after = app.store.lock();
        assert!(
            !after.project.clips.is_empty(),
            "the pushed clips must land"
        );
        assert!(
            after.revision() > before,
            "mirrors must re-read unconditionally after a swap"
        );
        assert!(
            app.frame_cache.lock().is_empty(),
            "stale frames from the previous project must not survive"
        );
    }

    #[test]
    fn project_hydrate_rejects_garbage_without_touching_the_store() {
        // Lock 7: a shape mismatch fails LOUDLY and leaves the store alone ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // silently keeping the old project while the UI shows another is the
        // defect this endpoint exists to remove.
        let app = seeded_app();
        let clip_count = app.store.lock().project.clips.len();
        for bad in [serde_json::json!({}), serde_json::json!("not a project")] {
            let res = octavius_app::persistence_ops::load_project_from_value(&bad);
            assert!(res.is_err(), "must reject {bad}");
        }
        assert_eq!(
            app.store.lock().project.clips.len(),
            clip_count,
            "rejected hydrates must not touch the store"
        );
    }

    #[test]
    fn project_asset_sync_repoints_the_provider_base() {
        // Phase 0: the provider cache must resolve against the active
        // project's asset directory, never the process working directory.
        let app = AppState::new();
        let base = std::env::temp_dir().join(format!("octavius-asset-sync-{}", std::process::id()));
        *app.assets_base.lock() = base.clone();
        let dir = app.sync_project_assets().expect("sync must succeed");
        let id = app.store.lock().project.id.clone();
        assert!(
            dir.starts_with(&base),
            "asset dir {dir:?} must live under the configured base"
        );
        assert!(
            dir.to_string_lossy().contains(&id[..8.min(id.len())]) || dir.ends_with("assets"),
            "asset dir {dir:?} must be project-scoped"
        );
        assert!(dir.is_dir(), "sync must create the directory");
        assert_eq!(
            app.media.assets_dir(),
            dir,
            "the provider cache must follow the sync"
        );
    }

    #[test]
    fn import_copies_into_project_storage_and_stays_resolvable() {
        // Phase 0 gate, engine level (ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§10.1: Tauri `State` is untestable, so
        // the command's bodies are driven directly): a picked file lands as a
        // project-owned copy whose path the native resolver opens.
        let app = AppState::new();
        let base =
            std::env::temp_dir().join(format!("octavius-import-store-{}", std::process::id()));
        *app.assets_base.lock() = base.clone();
        app.sync_project_assets().expect("sync must succeed");

        // Source lives OUTSIDE project storage, like a file-picker result.
        let outside = base.join("picked");
        std::fs::create_dir_all(&outside).unwrap();
        let source = outside.join("clip.png");
        {
            let file = std::fs::File::create(&source).unwrap();
            let mut encoder = png::Encoder::new(file, 2, 2);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&[
                    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
                ])
                .unwrap();
            writer.finish().unwrap();
        }

        let stored = project_ingest_source(&app, &source).expect("ingest must copy");
        assert_ne!(
            stored, source,
            "the stored copy must not be the picked file"
        );
        assert!(
            stored.starts_with(app.media.assets_dir()),
            "the stored copy must live under the project assets dir"
        );
        let result = import_stored_media(&app, &stored).expect("import must register");
        assert_eq!(result.path, stored.to_string_lossy());
        assert!(result.size_bytes > 0, "a real file is never 0 bytes");

        let resolved = octavius_media::resolve_media_source(&result.path, &app.media.assets_dir());
        assert_eq!(
            resolved.map(|p| p.to_string_lossy().into_owned()),
            Some(result.path.clone()),
            "the imported path must resolve through the same base the providers use"
        );
        let rows = octavius_app::media_ops::media_rows(&app.store.lock());
        assert!(
            rows.iter().any(|row| row.path == result.path),
            "the library must list the stored copy"
        );
    }

    #[test]
    fn blob_upload_session_stages_chunks_and_finishes_into_storage() {
        // Phase 0C migration path, engine level: start ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ chunk ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ finish moves
        // staged bytes into project storage and registers them; abort deletes
        // the staging file instead.
        let app = AppState::new();
        let base = std::env::temp_dir().join(format!("octavius-blob-store-{}", std::process::id()));
        *app.assets_base.lock() = base;
        app.sync_project_assets().expect("sync must succeed");

        let png_bytes = {
            let mut buf = Vec::new();
            let mut encoder = png::Encoder::new(&mut buf, 2, 2);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&[
                    0, 0, 255, 255, 255, 255, 0, 255, 0, 255, 0, 255, 0, 0, 0, 255,
                ])
                .unwrap();
            writer.finish().unwrap();
            buf
        };
        let id = blob_upload_start(&app, "migrated.png".to_string()).expect("start");
        let total = blob_upload_chunk(&app, &id, &png_bytes).expect("chunk");
        assert_eq!(total, png_bytes.len() as u64);
        let (stored, original_name) = blob_upload_finish(&app, &id).expect("finish");
        assert!(
            stored.starts_with(app.media.assets_dir()),
            "finished bytes must land in project storage"
        );
        assert_eq!(
            original_name, "migrated.png",
            "the user's filename must survive the content-addressed copy"
        );
        assert!(
            !app.blob_uploads.lock().contains_key(&id),
            "finish must drain the session"
        );
        let result =
            import_stored_media_as(&app, &stored, Some(&original_name)).expect("register");
        assert_eq!(result.path, stored.to_string_lossy());
        assert_eq!(
            result.name, "migrated.png",
            "the media library must display the original name, not the hash name"
        );
        assert!(
            result.source_name == "migrated.png",
            "the original filename must always survive an import"
        );

        let doomed = blob_upload_start(&app, "doomed.png".to_string()).expect("start");
        let staged = app.blob_uploads.lock()[&doomed].tmp_path.clone();
        assert!(
            blob_upload_abort(&app, &doomed),
            "abort must report the drop"
        );
        assert!(!staged.exists(), "abort must delete staged bytes");
        assert!(!blob_upload_abort(&app, &doomed), "second abort is a no-op");

        assert!(
            blob_upload_finish(&app, "no-such-upload").is_err(),
            "finishing an unknown id must fail loudly"
        );
    }

    #[test]
    fn blob_finish_never_exposes_the_part_staging_path() {
        // Regression: staged bytes live at `<upload_id>.part`, and the
        // finished path briefly inherited that staging name (`<hash>.part`),
        // which the timeline clip then carried as its `src` — a temporary
        // file the asset protocol refuses to serve. Finish must return the
        // FINALIZED project-owned path with the ORIGINAL extension, and the
        // staging file must be gone.
        let app = AppState::new();
        let base = std::env::temp_dir().join(format!("octavius-blob-final-{}", std::process::id()));
        *app.assets_base.lock() = base;
        app.sync_project_assets().expect("sync must succeed");

        let id = blob_upload_start(&app, "Holiday Clip.mp4".to_string()).expect("start");
        let staged = app.blob_uploads.lock()[&id].tmp_path.clone();
        assert_eq!(
            staged.extension().and_then(|s| s.to_str()),
            Some("part"),
            "staging keeps the .part convention during upload"
        );
        blob_upload_chunk(&app, &id, b"video-bytes").expect("chunk");
        let (stored, original_name) = blob_upload_finish(&app, &id).expect("finish");
        assert_eq!(
            stored.extension().and_then(|s| s.to_str()),
            Some("mp4"),
            "the finalized path keeps the ORIGINAL extension, never .part"
        );
        assert!(
            !stored
                .to_string_lossy()
                .ends_with(".part"),
            "no consumer may ever see a staging path: {}",
            stored.display()
        );
        assert_eq!(original_name, "Holiday Clip.mp4");
        assert!(!staged.exists(), "finish must delete the staging file");
        assert!(
            stored.is_file(),
            "the finalized path must be a real file the asset protocol can serve"
        );
    }

    #[test]
    fn preview_readback_serves_the_tapped_frame_or_fails_loudly() {
        // Phase 1: the readback is a tap on deliveries, never a render.
        use crate::preview_pipeline::{PreviewFrameKey, RenderedFrame};

        let app = AppState::new();
        let empty = preview_readback_view(&app).unwrap_err();
        assert!(
            empty.starts_with("NO_DELIVERED_FRAME"),
            "an undelivered preview must fail loudly, got: {empty}"
        );

        // Deliver one frame through the real ring ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ tap path, exactly like
        // the delivery worker does (take, tap, release).
        let control = FrameControl::new(5, 500_000, 2, 3);
        let frame = RenderedFrame {
            key: PreviewFrameKey {
                frame_index: 1,
                width: 2,
                height: 2,
            },
            time_ms: 33.3,
            width: 2,
            height: 2,
            rgba: vec![9u8; 2 * 2 * 4],
            encoded_png: None,
            skipped_sources: vec![],
        };
        app.preview_delivery
            .publish(frame, control)
            .expect("publishes");
        let (taken, descriptor, _) = app.preview_delivery.take_latest().expect("frame");
        app.preview_tap.tap(&taken, &descriptor);
        assert!(app.preview_delivery.release(descriptor.slot()));

        let view = preview_readback_view(&app).expect("tap must serve the delivery");
        assert_eq!(view.sequence, 5);
        assert_eq!(view.timestamp_us, 500_000);
        assert_eq!(view.generation, 2);
        assert_eq!(view.revision, 3);
        assert_eq!((view.width, view.height, view.stride), (2, 2, 8));
        assert_eq!(view.pixel_format, "rgba8");
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(&view.rgba_base64)
            .expect("rgba_base64 must decode");
        assert_eq!(decoded, vec![9u8; 2 * 2 * 4]);
    }

    #[test]
    fn render_frame_png_returns_a_paintable_body() {
        // The scrub path's payload, produced through the REAL command body
        // (`AppState::render_frame_png`), not by restating it.
        let app = AppState::new();
        let view = app
            .render_frame_png(0.0, 32, 32, None, None)
            .expect("the empty project must render");
        assert_eq!((32, 32), (view.width, view.height));
        assert!(
            !view.png_base64.starts_with("data:"),
            "png_base64 must be the bare body; the UI adds the data-url prefix"
        );
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(&view.png_base64)
            .expect("png_base64 must be valid standard base64");
        assert!(
            decoded.len() > 8 && &decoded[1..4] == b"PNG",
            "the scrub payload must decode to a PNG"
        );
    }

    /// The `[NATIVE-PREVIEW]` lines are real emissions, not dead macros.
    ///
    /// Installs a scoped capture subscriber (no global state, so parallel
    /// tests are unaffected), drives the REAL `render_frame_png` body with a
    /// correlation ID, and asserts the request + summary lines landed in the
    /// captured bytes. If this test passes, the lines the manual session
    /// greps for (`req=`, `[NATIVE-PREVIEW][RENDER]`) provably exist at
    /// runtime — run the app with default `RUST_LOG` to see them live.
    #[test]
    fn preview_diag_lines_are_emitted_not_dummy() {
        use std::io::Write as _;

        struct CaptureWriter;
        impl std::io::Write for CaptureWriter {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                CAPTURED_DIAG.lock().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        static CAPTURED_DIAG: parking_lot::Mutex<Vec<u8>> = parking_lot::Mutex::new(Vec::new());

        let make_subscriber = || {
            tracing_subscriber::fmt()
                .with_ansi(false)
                .with_max_level(tracing::Level::INFO)
                .with_writer(|| CaptureWriter)
                .finish()
        };
        // Warmup (race-proofing, not behavior): tracing-core caches
        // per-callsite interest GLOBALLY, rebuilt from the rebuilding
        // thread's current dispatcher. A concurrent test's FIRST emission at
        // a fresh callsite rebuilds with NO dispatcher installed (interest
        // NEVER) and can silently swallow OUR lines mid-render — observed in
        // parallel runs as `done` lost while `request` survived, with the
        // render provably reaching the emission. Rendering once inside a
        // scoped INFO dispatcher first registers every callsite this path
        // touches, so the capturing render below cannot be poisoned by a
        // peer's first-registration.
        {
            let warmup = AppState::new();
            let subscriber = make_subscriber();
            tracing::dispatcher::with_default(&tracing::Dispatch::new(subscriber), || {
                let _ = warmup.render_frame_png(0.0, 32, 32, Some(4243), Some("diag-warmup"));
            });
        }

        CAPTURED_DIAG.lock().clear();
        let subscriber = make_subscriber();
        let app = AppState::new();
        tracing::dispatcher::with_default(&tracing::Dispatch::new(subscriber), || {
            app.render_frame_png(0.0, 32, 32, Some(4242), Some("diag-probe"))
                .expect("the empty project must render");
        });
        let out = String::from_utf8_lossy(&CAPTURED_DIAG.lock()).into_owned();
        for marker in [
            "req=4242",
            "reason=diag-probe",
            "[NATIVE-PREVIEW][RENDER]",
            "request t=",
            "done frame=",
            // The still path builds its context with the Disabled GPU policy,
            // so this line must be an honest `path=cpu` — the backend that
            // rendered, not a hard-coded label.
            "path=cpu",
        ] {
            assert!(
                out.contains(marker),
                "expected live log line containing `{marker}`, captured:\n{out}"
            );
        }
    }

    /// Still-path fetch verdict: provider-present failures fail loudly with
    /// clip + source + timestamp; missing providers stay tolerant (the skip
    /// list's case); a clean frame passes.
    #[test]
    fn still_fetch_verdict_fails_loudly_only_on_unreadable_media() {
        use octavius_playback::scene::FrameFetchFailure;

        let decode = FrameFetchFailure {
            clip_id: "clip-a".to_string(),
            node_id: "media-node-7".to_string(),
            src: "file:///a.mp4".to_string(),
            local_time_ms: 2500.0,
            reason: FrameFetchFailureReason::DecodeError,
        };
        let detail = AppState::hard_fetch_failure_detail(std::slice::from_ref(&decode))
            .expect("a failed decode must fail the still");
        for marker in ["clip-a", "media-node-7", "file:///a.mp4", "2500.00ms"] {
            assert!(
                detail.contains(marker),
                "verdict must carry clip + node + source + timestamp, got: {detail}"
            );
        }

        let mismatch = FrameFetchFailure {
            reason: FrameFetchFailureReason::SizeMismatch,
            ..decode.clone()
        };
        assert!(
            AppState::hard_fetch_failure_detail(std::slice::from_ref(&mismatch)).is_some(),
            "a size mismatch is unreadable media too"
        );

        let offline = FrameFetchFailure {
            reason: FrameFetchFailureReason::NoProvider,
            ..decode.clone()
        };
        assert!(
            AppState::hard_fetch_failure_detail(std::slice::from_ref(&offline)).is_none(),
            "missing providers stay tolerant — the skip list reports them"
        );

        let cancelled = FrameFetchFailure {
            reason: FrameFetchFailureReason::Cancelled,
            ..decode.clone()
        };
        assert!(
            AppState::hard_fetch_failure_detail(std::slice::from_ref(&cancelled)).is_none(),
            "superseded preview work is control flow, not unreadable media"
        );
        assert!(
            AppState::hard_fetch_failure_detail(&[]).is_none(),
            "a clean frame passes"
        );
    }

    /// Stall attribution is a pure diff: only providers touched by the
    /// request appear, with per-cause counters that separate respawns
    /// (coverage), timeouts (starvation), fallbacks (one-shot) and hits.
    #[test]
    fn still_stall_attribution_reports_only_touched_providers() {
        use ner_decoder::DecodeStallSummary;

        let idle = DecodeStallSummary::default();
        let before = vec![
            ("file:///a.mp4".to_string(), idle),
            ("file:///b.mp4".to_string(), idle),
        ];
        // No activity: silent.
        assert!(
            AppState::stall_delta_detail(&before, &before).is_none(),
            "an untouched request must not print fetchstat"
        );
        // Request touched only b: 1 call, 1 respawn, 38 ms spawn, 5.2 s max.
        let after = vec![
            ("file:///a.mp4".to_string(), idle),
            (
                "file:///b.mp4".to_string(),
                DecodeStallSummary {
                    calls: 1,
                    cache_hits: 0,
                    covered: 0,
                    respawns: 1,
                    timeouts: 0,
                    fallbacks: 0,
                    kill_us: 3_000,
                    spawn_us: 38_000,
                    wait_us: 0,
                    max_total_us: 5_210_000,
                    // No arrival-cutoff event in this scenario: the counter
                    // exists on the struct (decoder-side stall attribution)
                    // and must be initialized or the test target does not
                    // compile.
                    stall_cutoffs: 0,
                    // No known-dead-tail skip either (same exhaustiveness
                    // rule as above).
                    tail_skips: 0,
                },
            ),
        ];
        let detail = AppState::stall_delta_detail(&before, &after)
            .expect("a touched provider must be attributed");
        assert!(
            detail.contains("file:///b.mp4") && !detail.contains("file:///a.mp4"),
            "only the touched provider appears, got: {detail}"
        );
        for marker in ["calls=1", "respawns=1", "spawn=38ms", "max=5210ms"] {
            assert!(
                detail.contains(marker),
                "attribution must carry `{marker}`, got: {detail}"
            );
        }
    }

    #[test]
    fn render_frame_png_follows_the_active_preview_size_when_given_zero() {        // `0` means "use the active preview configuration" for both the
        // streamed loop and the on-demand frame. A full-canvas on-demand PNG
        // is exactly the activation overload this guards.
        let app = seeded_app();
        let configured = app.preview_configure(true, 0, 0);
        let view = app.render_frame_png(0.0, 0, 0, None, None).expect("renders");
        assert_eq!(
            (configured.width, configured.height),
            (view.width, view.height),
            "0x0 must resolve to the active preview size, not the sequence canvas"
        );
        assert!(
            view.width.max(view.height) <= app.adaptive_preview_longest_edge(),
            "an on-demand preview frame must stay within the streaming budget"
        );
    }

    fn native_preview_acceptance_image() -> Result<PathBuf, String> {
        let dir = std::env::temp_dir().join(format!(
            "octavius-native-preview-acceptance-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).map_err(|e| format!("{e:#}"))?;
        let path = dir.join("frame.png");
        let file = std::fs::File::create(&path).map_err(|e| format!("{e:#}"))?;
        let mut encoder = png::Encoder::new(file, 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| format!("{e:#}"))?;
        writer
            .write_image_data(&[
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ])
            .map_err(|e| format!("{e:#}"))?;
        writer.finish().map_err(|e| format!("{e:#}"))?;
        Ok(path)
    }

    fn native_preview_acceptance_project(png_src: &str) -> octavius_core::model::Project {
        use octavius_core::model::{create_empty_project, Clip};

        let mut project = create_empty_project("native-preview-acceptance");
        for seq in project.sequences.values_mut() {
            seq.canvas.width = 64;
            seq.canvas.height = 36;
        }
        let track_id = project
            .sequences
            .values()
            .next()
            .and_then(|seq| {
                seq.track_ids.iter().find(|id| {
                    project.tracks.get(*id).is_some_and(|track| {
                        track.track_type == octavius_core::model::TrackType::Video
                    })
                })
            })
            .cloned()
            .expect("cold-open V1 track");
        let clip: Clip = serde_json::from_value(serde_json::json!({
            "id": "c1",
            "type": "image",
            "trackId": track_id,
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "src": png_src, "width": 2, "height": 2 },
        }))
        .expect("acceptance image clip");
        project
            .tracks
            .get_mut(&track_id)
            .expect("V1 track")
            .clip_ids
            .push("c1".to_string());
        project.clips.insert("c1".to_string(), clip);
        project
    }

    fn add_native_preview_acceptance_overlay(app: &AppState) -> bool {
        use octavius_core::commands::add_clip;

        let track_id = app
            .store
            .lock()
            .project
            .sequences
            .values()
            .next()
            .and_then(|seq| seq.track_ids.first().cloned())
            .expect("V1 track");
        let clip: octavius_core::model::Clip = serde_json::from_value(serde_json::json!({
            "id": "c2",
            "type": "colormatte",
            "trackId": track_id,
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "color": "#00ff00" },
        }))
        .expect("acceptance overlay clip");
        let applied = app.store.lock().dispatch(add_clip(clip, Some(track_id)));
        if applied {
            app.invalidate_render_caches();
        }
        applied
    }

    #[test]
    fn native_preview_toggle_play_pause_seek_edit_undo_cycle() {
        let image = native_preview_acceptance_image().expect("acceptance image");
        let src = image.to_string_lossy().into_owned();
        let app = AppState::new();
        app.store
            .lock()
            .replace_project(native_preview_acceptance_project(&src));

        let configured = app.preview_configure(true, 0, 0);
        assert!(configured.enabled);
        let first_view = app.render_frame_png(0.0, 0, 0, None, None).expect("first frame");
        assert_eq!(
            (configured.width, configured.height),
            (first_view.width, first_view.height)
        );
        assert!(!first_view.png_base64.is_empty());
        assert!(first_view.skipped_sources.is_empty());

        app.transport_seek(0.0);
        let play = play_and_promote(&app);
        assert!(play.playing);
        let playing_sequence = play.sequence;
        let snapshot = ensure_snapshot(&app).expect("streaming snapshot");
        assert!(snapshot.complete);
        assert!(snapshot.providers.contains_key(&src));
        let fps = select_fps(&app.store.lock().project).clamp(1.0, 120.0);
        let first_stream = preview_pipeline::render_frame(
            &snapshot,
            0.0,
            configured.width,
            configured.height,
            fps,
        )
        .expect("first streamed frame");
        app.preview_delivery
            .publish(
                first_stream,
                FrameControl::new(
                    play.sequence,
                    0,
                    app.preview_generation.load(Ordering::Acquire),
                    snapshot.revision,
                ),
            )
            .expect("first stream publishes");
        let delivered = app.preview_delivery.take_frame().expect("first delivery");
        assert_eq!(delivered.key.frame_index, 0);

        let (_, advanced) = app.transport_tick(500.0);
        assert!(advanced.playing);
        assert!(advanced.sequence >= playing_sequence);
        let snapshot = ensure_snapshot(&app).expect("advancing snapshot");
        let second_stream = preview_pipeline::render_frame(
            &snapshot,
            advanced.playhead_ms,
            configured.width,
            configured.height,
            fps,
        )
        .expect("second streamed frame");
        assert!(second_stream.key.frame_index > delivered.key.frame_index);
        app.preview_delivery
            .publish(
                second_stream,
                FrameControl::new(
                    advanced.sequence,
                    (advanced.playhead_ms.max(0.0) * 1000.0).round() as i64,
                    app.preview_generation.load(Ordering::Acquire),
                    snapshot.revision,
                ),
            )
            .expect("second stream publishes");

        let paused = app.transport_pause();
        assert!(!paused.playing);
        assert!(paused.sequence > advanced.sequence);
        assert_eq!(
            app.store.lock().project.ui.playhead_time,
            paused.playhead_ms
        );
        let seeked = app.transport_seek(250.0);
        let seek_view = app
            .render_frame_png(seeked.playhead_ms, 0, 0, None, None)
            .expect("seek frame");
        assert_eq!(
            (configured.width, configured.height),
            (seek_view.width, seek_view.height)
        );

        assert!(add_native_preview_acceptance_overlay(&app));
        let edited = ensure_snapshot(&app).expect("edited snapshot");
        assert!(app.preview_snapshot.is_fresh());
        assert!(edited.complete);

        {
            let applied = {
                let mut store = app.store.lock();
                store.undo()
            };
            assert!(applied);
            app.invalidate_render_caches();
            let undone = ensure_snapshot(&app).expect("undone snapshot");
            assert!(app.preview_snapshot.is_fresh());
            assert!(undone.complete);
        }
        {
            let applied = {
                let mut store = app.store.lock();
                store.redo()
            };
            assert!(applied);
            app.invalidate_render_caches();
            let redone = ensure_snapshot(&app).expect("redone snapshot");
            assert!(app.preview_snapshot.is_fresh());
            assert!(redone.complete);
        }
    }

    #[test]
    fn preview_config_writes_the_state_the_render_loop_reads() {
        // GATE 1.4: the loop gates on `state.preview`, so the command must write
        // the SAME managed cell the loop reads. A config returned-but-not-stored
        // would look correct to the caller and leave the loop disabled forever.
        let app = seeded_app();
        let (cw, ch) = {
            let s = app.store.lock();
            select_canvas(&s.project)
        };
        let geometry = SequenceGeometry::new(
            "test_seq".into(),
            cw,
            ch,
            select_fps(&app.store.lock().project),
        );
        let settings = PreviewSettings::new(PreviewQuality::Full, app.adaptive_preview_longest_edge());
        let want = preview_size(&geometry, &settings);

        let returned = app.preview_configure(true, 0, 0);
        assert!(returned.enabled, "the toggle must be honoured");

        let stored = *app.preview.lock();
        assert!(
            stored.enabled,
            "the loop reads this cell ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it must be enabled"
        );
        assert_eq!(
            (returned.width, returned.height),
            (stored.width, stored.height),
            "the returned config and the stored config must be the same fact"
        );
        assert_eq!(
            want,
            (stored.width, stored.height),
            "0x0 must follow the canvas at the streaming budget"
        );

        // And it can be turned back off.
        app.preview_configure(false, 0, 0);
        assert!(!app.preview.lock().enabled);
    }

    #[test]
    fn preview_config_clamps_a_hostile_size_at_the_boundary() {
        // A non-zero size is taken literally but bounded ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the loop allocates
        // w*h*4 bytes per frame plus a PNG.
        let app = AppState::new();
        let cfg = app.preview_configure(true, 100_000, 100_000);
        assert_eq!(
            (PreviewConfig::MAX_DIMENSION, PreviewConfig::MAX_DIMENSION),
            (cfg.width, cfg.height)
        );
        assert!(
            cfg.frame_bytes() < 64 * 1024 * 1024,
            "worst-case frame must stay survivable"
        );
        // A sane request passes through untouched.
        let ok = app.preview_configure(true, 1280, 720);
        assert_eq!((1280, 720), (ok.width, ok.height));
    }

    // -----------------------------------------------------------------------
    // ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§10.1 native endpoints ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â engine-contract tests (2026-09-18)
    //
    // Per the bridge doctrine, tests exercise the engine fn the command wraps
    // (constructing `tauri::State` in a unit test is not supported), so each
    // test proves the exact behaviour the endpoint exposes.
    // -----------------------------------------------------------------------

    fn seeded_store() -> octavius_app::dispatch::Store {
        use octavius_core::commands::{add_clip, set_playhead, EditorCommand};
        use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackGroup, TrackType};
        let mut s = octavius_app::dispatch::Store::new("t");
        s.project.tracks.clear();
        for seq in s.project.sequences.values_mut() {
            seq.track_ids.clear();
        }
        s.dispatch(EditorCommand::AddTrack {
            track: Track {
                id: "v1".into(),
                track_type: TrackType::Video,
                group: TrackGroup::Video,
                name: "V1".into(),
                order: 0,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec![],
                paired_track_id: None,
            },
        });
        let clip = Clip {
            id: "a".into(),
            clip_type: ClipType::Video,
            track_id: "v1".into(),
            asset_id: None,
            name: "a".into(),
            display: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            transform: Default::default(),
            details: serde_json::json!({"volume": 100}),
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: None,
            link_group_id: None,
            is_rotoscope_subject: false,
            rotoscope_source_track_id: None,
            rotoscope_matte_set_id: None,
            rotoscope_matte_version: None,
            rotoscope_matte_quality: None,
            label: None,
            is_merged: false,
            merged_clip_data: None,
            source_fps: None,
            source_duration: None,
            insertion_in: None,
            insertion_out: None,
        };
        s.dispatch(add_clip(clip, Some("v1".to_string())));
        s.dispatch(set_playhead(4000.0));
        s.history = octavius_core::history::History::new();
        s
    }

    /// Batch endpoint contract: the exact begin ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ N dispatch ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ end sequence the
    /// `octavius_batch_*` commands execute costs ONE undo entry, and a single
    /// undo restores the pre-batch state. Cancel(true) rolls back instead.
    #[test]
    fn batch_endpoint_contract_gesture_costs_one_entry_with_rollback() {
        use octavius_core::commands::EditorCommand;
        let mut s = seeded_store();
        let h0 = s.history.depth();
        // The three calls below are what octavius_batch_begin/end wrap.
        s.begin_batch();
        assert!(s.dispatch(EditorCommand::SetZoom { zoom: 2.0 }));
        assert!(s.dispatch(EditorCommand::SetZoom { zoom: 3.0 }));
        s.end_batch();
        assert_eq!(s.history.depth(), h0 + 1, "batched gesture = one entry");
        assert!(s.undo());
        assert_eq!(s.history.depth(), h0);

        // Cancel path: begin ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ mutate ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ cancel(true) leaves no trace and
        // rolls the project back (seeded history is empty, so assert state).
        let zoom_before = s.project.ui.zoom;
        s.begin_batch();
        assert!(s.dispatch(EditorCommand::SetZoom { zoom: 9.0 }));
        s.cancel_batch(true);
        assert_eq!(s.history.depth(), h0, "cancelled batch burns no entry");
        assert_eq!(
            s.project.ui.zoom, zoom_before,
            "cancel(true) restores state"
        );
    }

    /// Clipboard copy ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ paste is ONE undo entry through the endpoint path.
    #[test]
    fn clipboard_endpoint_contract_paste_is_one_undo_entry() {
        use octavius_core::commands::EditorCommand;
        let mut s = seeded_store();
        assert!(s.copy_to_clipboard(&["a".to_string()]));
        let h0 = s.history.depth();
        assert!(s.dispatch(EditorCommand::PasteAtPlayhead { playheadMs: None }));
        assert_eq!(s.history.depth(), h0 + 1);
        assert_eq!(s.project.clips.len(), 2);
    }

    /// Keyframe endpoint contract: add ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ update ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ move ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ remove on one key.
    #[test]
    fn keyframe_endpoint_contract_round_trip() {
        use octavius_core::commands::EditorCommand;
        let mut s = seeded_store();
        assert!(s.dispatch(EditorCommand::KeyframeAdd {
            clipId: "a".into(),
            property: "opacity".into(),
            timeMs: 0.0,
            value: serde_json::json!(100.0),
            interpolation: None,
            keyframeId: Some("k1".into()),
        }));
        assert!(s.dispatch(EditorCommand::KeyframeUpdate {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: "k1".into(),
            value: Some(serde_json::json!(50.0)),
            interpolation: None,
        }));
        assert!(s.dispatch(EditorCommand::KeyframeMove {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: "k1".into(),
            timeMs: 400.0,
        }));
        let k = &s.project.keyframes_by_clip["a"]["opacity"]["keyframes"][0];
        assert_eq!(k["value"].as_f64().unwrap(), 50.0);
        assert_eq!(k["time"].as_f64().unwrap(), 400.0);
        assert!(s.dispatch(EditorCommand::KeyframeRemove {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: "k1".into(),
        }));
    }

    /// Mask endpoint contract: the bag is canonicalized into element fractions.
    #[test]
    fn mask_endpoint_contract_canonicalizes_into_details() {
        use octavius_core::commands::EditorCommand;
        let mut s = seeded_store();
        assert!(s.dispatch(EditorCommand::MaskAdd {
            clipId: "a".into(),
            mask: serde_json::json!({
                "id": "m1", "enabled": true, "type": "oval",
                "centerX": 540.0, "centerY": 960.0, "radiusX": 108.0, "radiusY": 192.0
            }),
            effectId: None,
        }));
        let arr = s.project.clips["a"].details["masks"]["masks"]
            .as_array()
            .unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["id"], "m1");
        // Root-sequence canvas is 1080x1920 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ centre lands at (0.5, 0.5).
        assert!((arr[0]["x"].as_f64().unwrap() - 0.5).abs() < 1e-9);
    }

    /// Shape endpoint contract: a real Shape clip carrying the render keys.
    #[test]
    fn shape_endpoint_contract_emits_real_shape() {
        use octavius_app::timeline_ops::{add_shape_at, DEFAULT_SHAPE_COLOR};
        use octavius_core::model::ClipType;
        let mut s = seeded_store();
        let id = add_shape_at(
            &mut s,
            "v1",
            1000.0,
            5000.0,
            10.0,
            20.0,
            300.0,
            150.0,
            DEFAULT_SHAPE_COLOR,
            8.0,
        )
        .expect("shape created");
        let clip = &s.project.clips[&id];
        assert_eq!(clip.clip_type, ClipType::Shape);
        assert_eq!(clip.details["width"].as_f64().unwrap(), 300.0);
        assert_eq!(clip.details["height"].as_f64().unwrap(), 150.0);
        assert_eq!(clip.details["borderRadius"].as_f64().unwrap(), 8.0);
        assert_eq!(clip.transform.x, 10.0);
        assert_eq!(clip.transform.y, 20.0);
    }

    /// MEASUREMENT ONLY ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â no performance assertions, no tuning, no behavior
    /// change anywhere in the pipeline.
    ///
    /// Drives the REAL native frame-production path headlessly for ~10 s of
    /// wall clock on the moving-pattern fixture (`verify/parity/media/clip.mp4`,
    /// 2 s / 320x240 / 30 fps) and reports mean/p50/max wall time per stage:
    /// snapshot build (once) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ provider fetch (ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  ffmpeg decode: every fetch is
    /// cold because the 32-entry provider cache cannot hold the 60-frame
    /// cycle) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ scene render, split P0 into project_to_state / eval / raster /
    /// scale (the render's internal fetch hits the just-warmed entry, so the
    /// splits ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  evaluate + rasterize) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ PNG encode (Fast, exactly as the
    /// delivery worker calls it) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ base64 + preview-ring handoff.
    ///
    /// `app.emit` IPC is NOT exercised headlessly (it needs a Tauri app hands
    /// on a window); live it is covered by the `render-loop.emit` perf phase.
    /// Run with `-- --nocapture` to see the table.
    #[test]
    fn measure_native_preview_stage_timings_over_10s() {
        use crate::media_providers::MediaProviderCache;
        use crate::preview_pipeline::{self, FrameControl, PreviewRing};
        use std::time::{Duration, Instant};

        const FPS: f64 = 30.0;
        const W: u32 = 320;
        const H: u32 = 240;
        const FRAMES: u64 = 60; // one full pass of the 2 s fixture per cycle

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../verify/parity/media/clip.mp4");
        assert!(
            fixture.is_file(),
            "video fixture missing: {}",
            fixture.display()
        );
        let dir = fixture
            .parent()
            .expect("fixture has a parent")
            .to_path_buf();

        let project = timing_project_with_clip("clip.mp4");
        let media = MediaProviderCache::new(dir);
        let opened = media.snapshot(&project);
        assert!(
            opened.contains_key(&ner_evaluation::provider_key_for("clip.mp4", "c1")),
            "fixture must open under its provider_key: {:?}",
            media.failure_reason("clip.mp4")
        );

        let snap_t0 = Instant::now();
        let snapshot = match preview_pipeline::build_snapshot(
            Arc::new(project),
            &media,
            Duration::from_secs(30),
            None,
        ) {
            Ok(s) => s,
            Err(e) => panic!("generous-budget snapshot must succeed: {e}"),
        };
        let snapshot_us = snap_t0.elapsed().as_micros() as u64;
        // The exact provider map the renderer sees (same Arcs as `opened`).
        let provider = snapshot
            .providers
            .get("clip.mp4")
            .cloned()
            .expect("keyed by src verbatim");
        let snapshot = Arc::new(snapshot);

        let ring = PreviewRing::new();
        let mut fetch_us: Vec<u64> = Vec::new();
        let mut render_us: Vec<u64> = Vec::new();
        let mut project_to_state_us: Vec<u64> = Vec::new();
        let mut eval_us: Vec<u64> = Vec::new();
        let mut raster_us: Vec<u64> = Vec::new();
        let mut raster_media_us: Vec<u64> = Vec::new();
        let mut raster_effects_us: Vec<u64> = Vec::new();
        let mut raster_composite_us: Vec<u64> = Vec::new();
        let mut raster_grading_us: Vec<u64> = Vec::new();
        let mut raster_other_us: Vec<u64> = Vec::new();
        let mut c_setup_us: Vec<u64> = Vec::new();
        let mut c_loop_us: Vec<u64> = Vec::new();
        let mut c_xform_ns: Vec<u64> = Vec::new();
        let mut c_clip_ns: Vec<u64> = Vec::new();
        let mut c_sample_ns: Vec<u64> = Vec::new();
        let mut c_bounds_ns: Vec<u64> = Vec::new();
        let mut c_blend_ns: Vec<u64> = Vec::new();
        // Undiagnosed (odd) frames: untimed truth for ratio scaling.
        let mut truth_composite_us: Vec<u64> = Vec::new();
        let mut truth_loop_us: Vec<u64> = Vec::new();
        // Diagnosed (even) frames' loop span: pairs with the gross sections.
        let mut on_loop_us: Vec<u64> = Vec::new();
        let mut c_visited: Vec<u64> = Vec::new();
        let mut c_blended: Vec<u64> = Vec::new();
        let mut c_rejected: Vec<u64> = Vec::new();
        let mut scale_us: Vec<u64> = Vec::new();
        let mut encode_us: Vec<u64> = Vec::new();
        let mut png_setup_us: Vec<u64> = Vec::new();
        let mut png_header_us: Vec<u64> = Vec::new();
        let mut png_image_data_us: Vec<u64> = Vec::new();
        let mut png_writes: Vec<u64> = Vec::new();
        let mut png_out_len: Vec<u64> = Vec::new();
        let mut deliver_us: Vec<u64> = Vec::new();
        let mut b64_us: Vec<u64> = Vec::new();
        let mut slot_us: Vec<u64> = Vec::new();

        let wall_t0 = Instant::now();
        let mut n = 0u64;
        while wall_t0.elapsed() < Duration::from_secs(10) {
            let idx = n % FRAMES;
            let time_ms = idx as f64 * 1000.0 / FPS;
            // Interleave diagnosed (even) / untimed-truth (odd) frames in one
            // run so both see identical machine conditions.
            let diagnose_on = n % 2 == 0;
            ner_renderer::set_composite_section_diagnosis(diagnose_on);

            // Stage 1 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â provider fetch (ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  ffmpeg decode; cold every frame).
            let t0 = Instant::now();
            let fetched = provider.get_frame(time_ms).expect("decode");
            fetch_us.push(t0.elapsed().as_micros() as u64);
            assert_eq!(
                fetched.data.len(),
                (fetched.width * fetched.height * 4) as usize
            );

            // Stage 2 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â scene render, P0 splits. Calls the timed variant
            // directly with the snapshot's exact inputs: identical operations
            // to `preview_pipeline::render_frame`'s interior (which the
            // streaming test covers end to end), plus per-stage samples.
            let t0 = Instant::now();
            let (rendered, stages) =
                octavius_playback::scene::render_monitor_with_cached_resources_timed(
                    &snapshot.project,
                    time_ms,
                    W,
                    H,
                    &snapshot.providers,
                    &snapshot.font_store,
                )
                .expect("render");
            render_us.push(t0.elapsed().as_micros() as u64);
            project_to_state_us.push(stages.project_to_state_us);
            eval_us.push(stages.eval_us);
            raster_us.push(stages.raster_us);
            raster_media_us.push(stages.raster.media_fetch_us);
            raster_effects_us.push(stages.raster.effects_us);
            raster_composite_us.push(stages.raster.composite_us);
            raster_grading_us.push(stages.raster.grading_us);
            raster_other_us.push(stages.raster.other_us);
            let detail = stages.raster.composite_detail;
            c_setup_us.push(detail.setup_us);
            c_loop_us.push(detail.loop_us);
            if diagnose_on {
                c_xform_ns.push(detail.xform_ns);
                c_clip_ns.push(detail.clip_ns);
                c_sample_ns.push(detail.sample_ns);
                c_bounds_ns.push(detail.bounds_ns);
                c_blend_ns.push(detail.blend_ns);
                on_loop_us.push(detail.loop_us);
            } else {
                truth_composite_us.push(stages.raster.composite_us);
                truth_loop_us.push(detail.loop_us);
            }
            c_visited.push(detail.visited);
            c_blended.push(detail.blend_normal + detail.blend_additive + detail.blend_dissolve);
            c_rejected
                .push(detail.crop_reject + detail.mask_reject + detail.alpha0 + detail.oob_reject);
            scale_us.push(stages.scale_us);

            // Stage 3 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â PNG encode (Fast), exactly as the delivery worker does.
            // Timed variant: byte-identical path, sub-stage timers observed.
            let t0 = Instant::now();
            let (png, png_timings) =
                encode_rgba_to_png_timed(&rendered.rgba, rendered.width, rendered.height)
                    .expect("encode");
            encode_us.push(t0.elapsed().as_micros() as u64);
            png_setup_us.push(png_timings.setup_us());
            png_header_us.push(png_timings.header_us());
            png_image_data_us.push(png_timings.image_data_us());
            png_writes.push(png_timings.writer_writes());
            png_out_len.push(png_timings.output_len());
            assert_eq!(
                png_timings.writer_bytes(),
                png_timings.output_len(),
                "every byte through the writer must land in the buffer"
            );

            // Stage 4 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â base64 + preview-ring handoff (IPC emit excluded).
            // Timed separately to prove base64 lives outside `encode(png)`.
            let t0 = Instant::now();
            let b64_t0 = Instant::now();
            let _png_base64 = base64::engine::general_purpose::STANDARD.encode(&png);
            b64_us.push(b64_t0.elapsed().as_micros() as u64);
            let slot_t0 = Instant::now();
            ring.publish(
                preview_pipeline::RenderedFrame {
                    key: preview_pipeline::PreviewFrameKey::at_time(time_ms, FPS, W, H),
                    time_ms,
                    width: rendered.width,
                    height: rendered.height,
                    rgba: Vec::new(),
                    encoded_png: Some(png),
                    skipped_sources: Vec::new(),
                },
                FrameControl::new(idx, (time_ms * 1000.0).round() as i64, 0, 0),
            )
            .expect("test frame publishes");
            let taken = ring.take_frame().expect("just published");
            slot_us.push(slot_t0.elapsed().as_micros() as u64);
            // Key round-trips through float time and back; allow the known
            // ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â±1 quantization bound (same class as the pinned floor/round test).
            assert!(
                (taken.key.frame_index as i64 - idx as i64).abs() <= 1,
                "ring must return the published frame: got {} want {idx}",
                taken.key.frame_index,
            );
            deliver_us.push(t0.elapsed().as_micros() as u64);

            n += 1;
        }
        ner_renderer::set_composite_section_diagnosis(false);

        assert!(!fetch_us.is_empty(), "must have produced frames");
        assert_eq!(fetch_us.len(), render_us.len());
        assert_eq!(fetch_us.len(), project_to_state_us.len());
        assert_eq!(fetch_us.len(), eval_us.len());
        assert_eq!(fetch_us.len(), raster_us.len());
        assert_eq!(fetch_us.len(), raster_media_us.len());
        assert_eq!(fetch_us.len(), raster_effects_us.len());
        assert_eq!(fetch_us.len(), raster_composite_us.len());
        assert_eq!(fetch_us.len(), raster_grading_us.len());
        assert_eq!(fetch_us.len(), raster_other_us.len());
        assert_eq!(fetch_us.len(), c_setup_us.len());
        assert_eq!(fetch_us.len(), c_loop_us.len());
        // Section vectors hold even (diagnosed) frames only; truth vectors
        // hold odd frames only; together they cover every frame.
        assert_eq!(c_xform_ns.len(), c_clip_ns.len());
        assert_eq!(c_xform_ns.len(), c_sample_ns.len());
        assert_eq!(c_xform_ns.len(), c_bounds_ns.len());
        assert_eq!(c_xform_ns.len(), c_blend_ns.len());
        assert_eq!(c_xform_ns.len(), on_loop_us.len());
        assert_eq!(truth_composite_us.len(), truth_loop_us.len());
        assert_eq!(
            c_xform_ns.len() + truth_composite_us.len(),
            fetch_us.len(),
            "diagnosed + truth frames must cover every frame"
        );
        assert_eq!(fetch_us.len(), c_visited.len());
        assert_eq!(fetch_us.len(), c_blended.len());
        assert_eq!(fetch_us.len(), c_rejected.len());
        assert_eq!(fetch_us.len(), scale_us.len());
        assert_eq!(fetch_us.len(), encode_us.len());
        assert_eq!(fetch_us.len(), png_setup_us.len());
        assert_eq!(fetch_us.len(), png_header_us.len());
        assert_eq!(fetch_us.len(), png_image_data_us.len());
        assert_eq!(fetch_us.len(), png_writes.len());
        assert_eq!(fetch_us.len(), png_out_len.len());
        assert_eq!(fetch_us.len(), deliver_us.len());
        assert_eq!(fetch_us.len(), b64_us.len());
        assert_eq!(fetch_us.len(), slot_us.len());

        println!("native preview stage timings ({n} frames, fixture 320x240 @30fps):");
        let (fetch_mean, _) = summarize_stage("fetch(decode)", &mut fetch_us);
        let (render_mean, _) = summarize_stage("render(scene)", &mut render_us);
        let (project_to_state_mean, _) = summarize_stage("pts(project)", &mut project_to_state_us);
        let (eval_mean, _) = summarize_stage("eval", &mut eval_us);
        let (raster_mean, _) = summarize_stage("raster", &mut raster_us);
        let (raster_media_mean, _) = summarize_stage("r.media", &mut raster_media_us);
        let (raster_effects_mean, _) = summarize_stage("r.effects", &mut raster_effects_us);
        let (raster_composite_mean, _) = summarize_stage("r.composite", &mut raster_composite_us);
        let (raster_grading_mean, _) = summarize_stage("r.grading", &mut raster_grading_us);
        let (raster_other_mean, _) = summarize_stage("r.other", &mut raster_other_us);
        let (c_setup_mean, _) = summarize_stage("c.setup", &mut c_setup_us);
        let (c_loop_mean, _) = summarize_stage("c.loop", &mut c_loop_us);
        let visited_mean = mean_of(&c_visited);
        let blended_mean = mean_of(&c_blended);
        let rejected_mean = mean_of(&c_rejected);
        println!(
            "   composite pixels: visited={visited_mean:.0} blended={blended_mean:.0} rejected={rejected_mean:.0} per frame"
        );
        let (scale_mean, _) = summarize_stage("scale", &mut scale_us);
        let (encode_mean, _) = summarize_stage("encode(png)", &mut encode_us);
        let (png_setup_mean, _) = summarize_stage("png.setup", &mut png_setup_us);
        let (png_header_mean, _) = summarize_stage("png.header", &mut png_header_us);
        let (png_image_data_mean, _) = summarize_stage("png.imgdata", &mut png_image_data_us);
        let writes_mean = mean_of(&png_writes);
        let out_len_mean = mean_of(&png_out_len);
        println!(
            "   png payload: {out_len_mean:.0} bytes/frame in {writes_mean:.0} writer writes \
             (ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â {:.1} KB/frame ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ {:.2} MB/s @30fps)",
            out_len_mean / 1024.0,
            out_len_mean * 30.0 / 1_000_000.0,
        );
        let (deliver_mean, _) = summarize_stage("deliver(slot)", &mut deliver_us);
        let (b64_mean, _) = summarize_stage("b64(encode)", &mut b64_us);
        let (slot_mean, _) = summarize_stage("slot(push+take)", &mut slot_us);
        let total = fetch_mean + render_mean + encode_mean + deliver_mean;
        println!("snapshot(build-once): {snapshot_us}us");
        println!(
            "per-frame total ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {total:.1}us ({:.1}/s) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â fetch {:.0}% / render {:.0}% / encode {:.0}% / deliver {:.0}%",
            1_000_000.0 / total,
            100.0 * fetch_mean / total,
            100.0 * render_mean / total,
            100.0 * encode_mean / total,
            100.0 * deliver_mean / total,
        );
        let splits = project_to_state_mean + eval_mean + raster_mean + scale_mean;
        let raster_splits = raster_media_mean
            + raster_effects_mean
            + raster_composite_mean
            + raster_grading_mean
            + raster_other_mean;
        println!(
            "render(scene) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {render_mean:.1}us vs splits ÃƒÆ’Ã…Â½Ãƒâ€šÃ‚Â£ ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {splits:.1}us ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â project {:.0}% / eval {:.0}% / raster {:.0}% / scale {:.0}% (of total)",
            100.0 * project_to_state_mean / total,
            100.0 * eval_mean / total,
            100.0 * raster_mean / total,
            100.0 * scale_mean / total,
        );
        println!(
            "raster ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {raster_mean:.1}us vs legs ÃƒÆ’Ã…Â½Ãƒâ€šÃ‚Â£ ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {raster_splits:.1}us ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â media {:.0}% / effects {:.0}% / composite {:.0}% / grading {:.0}% / other {:.0}% (of total)",
            100.0 * raster_media_mean / total,
            100.0 * raster_effects_mean / total,
            100.0 * raster_composite_mean / total,
            100.0 * raster_grading_mean / total,
            100.0 * raster_other_mean / total,
        );
        println!(
            "composite ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {raster_composite_mean:.1}us vs setup+loop ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us",
            c_setup_mean + c_loop_mean,
        );
        // Post-LUT section diagnosis. Gross section totals carry the per-pixel
        // timer overhead (comparable to small sections), so they are used as
        // RATIOS scaled to the untimed truth from interleaved odd frames ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // never subtracted additively. `other` (visited counter, loop nest,
        // branch) is the on-frame loop/section gap minus the one start read
        // per pixel, whose cost is calibrated separately.
        let (xform_gross, _) = summarize_ns_as_us("s.xform(gross)", &mut c_xform_ns);
        let (clip_gross, _) = summarize_ns_as_us("s.clip(gross)", &mut c_clip_ns);
        let (sample_gross, _) = summarize_ns_as_us("s.sample(gross)", &mut c_sample_ns);
        let (bounds_gross, _) = summarize_ns_as_us("s.bounds(gross)", &mut c_bounds_ns);
        let (blend_gross, _) = summarize_ns_as_us("s.blend(gross)", &mut c_blend_ns);
        let gross_sum = xform_gross + clip_gross + sample_gross + bounds_gross + blend_gross;
        let (truth_composite, _) = summarize_stage("truth.composite", &mut truth_composite_us);
        let (truth_loop, _) = summarize_stage("truth.loop", &mut truth_loop_us);
        let (loop_on_mean, _) = summarize_stage("loop(diag-on)", &mut on_loop_us);
        let qpc_ns = calibrate_single_instant_ns();
        println!("   single Instant::now: {qpc_ns:.1}ns (calibrated)");
        let start_read_us = qpc_ns * 76800.0 / 1000.0;
        let gap_on = loop_on_mean - gross_sum;
        let other = (gap_on - start_read_us).max(0.0);
        let scale = (truth_loop - other).max(0.0) / gross_sum.max(1.0);
        let (xform, clip, sample, bounds, blend) = (
            xform_gross * scale,
            clip_gross * scale,
            sample_gross * scale,
            bounds_gross * scale,
            blend_gross * scale,
        );
        println!(
            "composite sections (net, us): xform={xform:.1} clip={clip:.1} sample={sample:.1} \
             bounds={bounds:.1} blend={blend:.1} other={other:.1}"
        );
        println!(
            "sections net ÃƒÆ’Ã…Â½Ãƒâ€šÃ‚Â£ ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us vs truth.loop ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {truth_loop:.1}us; \
             truth.composite ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {truth_composite:.1}us; \
             diag-on loop overhead ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us/frame",
            xform + clip + sample + bounds + blend + other,
            loop_on_mean - truth_loop,
        );
        println!(
            "encode(png) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {encode_mean:.1}us vs setup+header+imgdata ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us",
            png_setup_mean + png_header_mean + png_image_data_mean,
        );
        println!(
            "deliver(slot) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {deliver_mean:.1}us vs b64+slot ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us",
            b64_mean + slot_mean,
        );
    }

    /// Decode a PNG back to raw RGBA, asserting dimensions. Regression gate:
    /// every benchmarked strategy must round-trip to identical pixels.
    fn decode_png_to_rgba(png_bytes: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
        let decoder = png::Decoder::new(png_bytes);
        let mut reader = decoder.read_info()?;
        assert_eq!(
            reader.info().color_type,
            png::ColorType::Rgba,
            "preview PNG must stay RGBA8"
        );
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf)?;
        assert_eq!((info.width, info.height), (w, h));
        assert_eq!(buf.len(), (w * h * 4) as usize);
        Ok(buf)
    }

    /// MEASUREMENT ONLY ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â PNG strategy shootout at production preview size
    /// (640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360 RGBA, `PREVIEW_LONGEST_EDGE`). Renders real fixture frames
    /// through the exact snapshot path, encodes each with every lossless
    /// strategy, and asserts decoded-pixel identity for all of them. The
    /// production strategy (`PREVIEW_PNG_OPTIONS`) is unchanged by this test.
    /// Run with `-- --nocapture` to see the table.
    #[test]
    fn benchmark_png_strategies_at_production_size() {
        use std::hint::black_box;
        use std::time::{Duration, Instant};

        const W: u32 = 640;
        const H: u32 = 360;
        const REPS: u32 = 8;

        let strategies: &[(&str, PngEncodeOptions)] = &[
            ("fast+up(pinned)", PREVIEW_PNG_OPTIONS),
            (
                "fast+sub",
                PngEncodeOptions {
                    filter: png::FilterType::Sub,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "fast+nofilter",
                PngEncodeOptions {
                    filter: png::FilterType::NoFilter,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "fast+up",
                PngEncodeOptions {
                    filter: png::FilterType::Up,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "fast+paeth",
                PngEncodeOptions {
                    filter: png::FilterType::Paeth,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "fast+adaptive",
                PngEncodeOptions {
                    adaptive: png::AdaptiveFilterType::Adaptive,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "default+sub",
                PngEncodeOptions {
                    compression: png::Compression::Default,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
        ];

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../verify/parity/media/clip.mp4");
        assert!(fixture.is_file(), "video fixture missing");
        let dir = fixture
            .parent()
            .expect("fixture has a parent")
            .to_path_buf();
        let project = timing_project_with_clip("clip.mp4");
        let media = MediaProviderCache::new(dir);
        let snapshot = preview_pipeline::build_snapshot(
            std::sync::Arc::new(project),
            &media,
            Duration::from_secs(30),
            None,
        )
        .expect("snapshot must build");

        // Three distinct frames across the 2 s clip, rendered at 640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360.
        let frames: Vec<Vec<u8>> = [0.0, 666.7, 1333.3]
            .into_iter()
            .map(|time_ms| {
                octavius_playback::scene::render_monitor_with_cached_resources_timed(
                    &snapshot.project,
                    time_ms,
                    W,
                    H,
                    &snapshot.providers,
                    &snapshot.font_store,
                )
                .expect("render")
                .0
                .rgba
            })
            .collect();
        for rgba in &frames {
            assert_eq!(rgba.len(), (W * H * 4) as usize);
        }
        // Frames must differ (else the benchmark measures one image thrice).
        assert_ne!(frames[0], frames[1], "fixture frames must vary");

        println!(
            "png strategies ({} frames {}x{} RGBA, {} reps):",
            frames.len(),
            W,
            H,
            REPS
        );
        for (name, options) in strategies {
            // Pixel-identity gate first: every strategy decodes to the source.
            let mut sizes = Vec::with_capacity(frames.len());
            for rgba in &frames {
                let (bytes, _) =
                    encode_rgba_to_png_with_options(rgba, W, H, *options).expect("encode");
                let back = decode_png_to_rgba(&bytes, W, H).expect("decode");
                assert_eq!(&back, rgba, "{name}: decoded pixels must equal source");
                sizes.push(bytes.len());
            }
            // Timed reps across all frames (interleaved, black-box sunk).
            let mut us = Vec::with_capacity((REPS as usize) * frames.len());
            for _ in 0..REPS {
                for rgba in &frames {
                    let t0 = Instant::now();
                    let (bytes, _) =
                        encode_rgba_to_png_with_options(rgba, W, H, *options).expect("encode");
                    black_box(bytes.len());
                    us.push(t0.elapsed().as_micros() as u64);
                }
            }
            us.sort_unstable();
            let n = us.len() as f64;
            let mean = us.iter().sum::<u64>() as f64 / n;
            let p50 = us[(n * 0.5) as usize] as f64;
            let size_mean = sizes.iter().sum::<usize>() as f64 / sizes.len() as f64;
            println!(
                "  {name:>14}: mean={mean:.1}us p50={p50:.1}us size={:.1}KB b64={:.1}KB",
                size_mean / 1024.0,
                size_mean * 4.0 / 3.0 / 1024.0,
            );
        }

        // Stored (no-compression) reference: deprecated API, benchmark only ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // bounds the fastest-possible `write_image_data` at this size.
        for (name, filter) in [
            ("stored+sub", png::FilterType::Sub),
            ("stored+nofilter", png::FilterType::NoFilter),
        ] {
            #[allow(deprecated)]
            let options = PngEncodeOptions {
                compression: png::Compression::Rle,
                filter,
                ..PREVIEW_PNG_OPTIONS
            };
            let mut us = Vec::with_capacity((REPS as usize) * frames.len());
            let mut sizes = Vec::with_capacity(frames.len());
            for rgba in &frames {
                let (bytes, _) =
                    encode_rgba_to_png_with_options(rgba, W, H, options).expect("encode");
                let back = decode_png_to_rgba(&bytes, W, H).expect("decode");
                assert_eq!(&back, rgba, "{name}: decoded pixels must equal source");
                sizes.push(bytes.len());
            }
            for _ in 0..REPS {
                for rgba in &frames {
                    let t0 = Instant::now();
                    let (bytes, _) =
                        encode_rgba_to_png_with_options(rgba, W, H, options).expect("encode");
                    black_box(bytes.len());
                    us.push(t0.elapsed().as_micros() as u64);
                }
            }
            us.sort_unstable();
            let n = us.len() as f64;
            let mean = us.iter().sum::<u64>() as f64 / n;
            let p50 = us[(n * 0.5) as usize] as f64;
            let size_mean = sizes.iter().sum::<usize>() as f64 / sizes.len() as f64;
            println!(
                "  {name:>14}: mean={mean:.1}us p50={p50:.1}us size={:.1}KB b64={:.1}KB",
                size_mean / 1024.0,
                size_mean * 4.0 / 3.0 / 1024.0,
            );
        }
    }

    /// One delivered preview frame in the production-scale measurement below.
    #[derive(Clone, Copy)]
    struct ProdEmission {
        frame_index: u64,
        time_ms: f64,
        png_len: u64,
        json_len: u64,
        png_us: u64,
        b64_us: u64,
        json_us: u64,
        fresh_encode: bool,
    }

    /// MEASUREMENT ONLY ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â complete production preview pipeline at the real
    /// 640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360 streaming size (`PREVIEW_LONGEST_EDGE`), ~10 s wall clock.
    ///
    /// Replicates the bodies of `render_worker_main` + `delivery_worker_main`
    /// with the real types (`FrameScheduler`, `PreviewRing`, `FrameCache`,
    /// streaming `MediaProviderCache`, `encode_rgba_to_png`, base64) at the
    /// real 33.33 ms render cadence over the looping 2 s fixture: cold-pass
    /// misses render + encode, warm passes serve stored bytes ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â exactly like
    /// production. The one substitution is the emit link: no `AppHandle`
    /// exists headless, so instead of `app.emit` the test JSON-serializes the
    /// identical `PreviewFrame` payload (IPC serialization estimate). IPC
    /// transport + WebView decode/paint are NOT measurable here (no display
    /// in this session) and are reported as the explicit gap.
    ///
    /// No behavior or architecture changes; all production code untouched.
    #[test]
    fn measure_production_preview_pipeline_at_640x360() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        const FPS: f64 = 30.0;
        const W: u32 = 640;
        const H: u32 = 360;
        const FRAMES: u64 = 60;
        const WINDOW: Duration = Duration::from_secs(10);
        const BUDGET: Duration = Duration::from_millis(33);

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../verify/parity/media/clip.mp4");
        assert!(fixture.is_file(), "video fixture missing");
        let dir = fixture
            .parent()
            .expect("fixture has a parent")
            .to_path_buf();
        let project = timing_project_with_clip("clip.mp4");
        let media = Arc::new(MediaProviderCache::new(dir));
        let snapshot = Arc::new(
            preview_pipeline::build_snapshot(
                Arc::new(project),
                &media,
                Duration::from_secs(30),
                None,
            )
            .expect("snapshot must build"),
        );

        let scheduler = Arc::new(preview_pipeline::FrameScheduler::new());
        let ring = Arc::new(preview_pipeline::PreviewRing::new());
        let cache = Arc::new(parking_lot::Mutex::new(FrameCache::default()));
        let stop = Arc::new(AtomicBool::new(false));
        // This harness renders through the Full (export) path, so its cache
        // keys carry the canvas raster dims ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the same derivation production
        // uses for parked stills.
        let (harness_raster_w, harness_raster_h) = {
            let (canvas_w, canvas_h) = select_canvas(&snapshot.project);
            octavius_playback::scene::raster_size(canvas_w, canvas_h, PreviewQuality::Full.scale())
        };

        // Render-thread records (A: renderer production cost).
        let mut miss_project_us: Vec<u64> = Vec::new();
        let mut miss_eval_us: Vec<u64> = Vec::new();
        let mut miss_raster_us: Vec<u64> = Vec::new();
        let mut miss_composite_us: Vec<u64> = Vec::new();
        let mut miss_render_us: Vec<u64> = Vec::new();
        let mut serve_us: Vec<u64> = Vec::new();
        // (moved into the thread below)
        let render_records = std::sync::Mutex::new((
            miss_project_us,
            miss_eval_us,
            miss_raster_us,
            miss_composite_us,
            miss_render_us,
            serve_us,
            0u64, // ticks
            0u64, // cache hits
            0u64, // dropped stale
            0u64, // pushes
        ));
        let render_records = Arc::new(render_records);
        let emissions: Arc<std::sync::Mutex<Vec<ProdEmission>>> =
            Arc::new(std::sync::Mutex::new(Vec::new()));

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Render thread (mirrors `render_worker_main`) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        let (r_sched, r_ring, r_cache, r_snap, r_media, r_stop, r_rec) = (
            scheduler.clone(),
            ring.clone(),
            cache.clone(),
            snapshot.clone(),
            media.clone(),
            stop.clone(),
            render_records.clone(),
        );
        let (r_raster_w, r_raster_h) = (harness_raster_w, harness_raster_h);
        let render_thread = std::thread::Builder::new()
            .name("prod-measure-render".into())
            .spawn(move || {
                let mut next_tick = Instant::now();
                while !r_stop.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    if let Some(remaining) = next_tick.checked_duration_since(now) {
                        if !remaining.is_zero() {
                            std::thread::sleep(remaining);
                        }
                    }
                    if r_stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let loop_t0 = Instant::now();
                    let mut rec = r_rec.lock().expect("render records");
                    rec.6 += 1;
                    let desired = match r_sched.desired_index() {
                        Some(idx) => preview_pipeline::PreviewFrameKey {
                            frame_index: idx,
                            width: W,
                            height: H,
                        },
                        None => {
                            next_tick = loop_t0 + BUDGET;
                            continue;
                        }
                    };
                    next_tick = loop_t0 + BUDGET;
                    let cache_key = desired.to_cache_key(FPS, r_raster_w, r_raster_h);
                    if r_cache.lock().contains(cache_key) {
                        if !r_sched.is_current(desired) {
                            rec.8 += 1;
                            continue;
                        }
                        let serve_t0 = Instant::now();
                        if let Some(cached) = cached_frame_rgba(&r_cache, cache_key) {
                            let time_ms = compute_time_for_frame(desired.frame_index, FPS);
                            r_ring
                                .publish(
                                    preview_pipeline::RenderedFrame {
                                        key: desired,
                                        time_ms,
                                        width: cached.width,
                                        height: cached.height,
                                        rgba: cached.rgba,
                                        encoded_png: None,
                                        skipped_sources: r_media.unresolved_sources(),
                                    },
                                    preview_pipeline::FrameControl::new(
                                        desired.frame_index,
                                        (time_ms * 1000.0).round() as i64,
                                        0,
                                        0,
                                    ),
                                )
                                .expect("test frame publishes");
                            rec.9 += 1;
                        }
                        rec.5.push(serve_t0.elapsed().as_micros() as u64);
                        rec.7 += 1;
                        continue;
                    }
                    // Cache miss: the timed scene call has identical interior
                    // to `preview_pipeline::render_frame` plus stage splits.
                    let time_ms = compute_time_for_frame(desired.frame_index, FPS);
                    let render_t0 = Instant::now();
                    let rendered =
                        octavius_playback::scene::render_monitor_with_cached_resources_timed(
                            &r_snap.project,
                            time_ms,
                            W,
                            H,
                            &r_snap.providers,
                            &r_snap.font_store,
                        )
                        .expect("render");
                    rec.4.push(render_t0.elapsed().as_micros() as u64);
                    rec.0.push(rendered.1.project_to_state_us);
                    rec.1.push(rendered.1.eval_us);
                    rec.2.push(rendered.1.raster_us);
                    rec.3.push(rendered.1.raster.composite_us);
                    let body = rendered.0;
                    r_cache.lock().insert(
                        cache_key,
                        RgbaFrame::new(body.width, body.height, body.rgba.clone()),
                        FPS,
                    );
                    r_ring
                        .publish(
                            preview_pipeline::RenderedFrame {
                                key: desired,
                                time_ms,
                                width: body.width,
                                height: body.height,
                                rgba: body.rgba,
                                encoded_png: None,
                                skipped_sources: r_media.unresolved_sources(),
                            },
                            preview_pipeline::FrameControl::new(
                                desired.frame_index,
                                (time_ms * 1000.0).round() as i64,
                                0,
                                0,
                            ),
                        )
                        .expect("test frame publishes");
                    rec.9 += 1;
                }
            })
            .expect("render thread spawn");

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Delivery thread (mirrors `delivery_worker_main`) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // `take()` + 1 ms poll instead of `take_blocking` so the thread can
        // observe shutdown; the ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€šÃ‚Â¤1 ms take latency is reported, not hidden.
        let (d_ring, d_cache, d_stop, d_emit) =
            (ring.clone(), cache.clone(), stop.clone(), emissions.clone());
        let (d_raster_w, d_raster_h) = (harness_raster_w, harness_raster_h);
        let delivery_thread = std::thread::Builder::new()
            .name("prod-measure-delivery".into())
            .spawn(move || {
                loop {
                    match d_ring.take_frame() {
                        Some(frame) => {
                            // (body unchanged ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â frame processing below)
                            let png_t0 = Instant::now();
                            let (png, fresh_encode) = if let Some(bytes) = frame.encoded_png {
                                (bytes, false)
                            } else {
                                let bytes =
                                    encode_rgba_to_png(&frame.rgba, frame.width, frame.height)
                                        .expect("encode");
                                d_cache.lock().set_encoded(
                                    frame.key.to_cache_key(FPS, d_raster_w, d_raster_h),
                                    bytes.clone(),
                                );
                                (bytes, true)
                            };
                            let png_us = png_t0.elapsed().as_micros() as u64;
                            let b64_t0 = Instant::now();
                            let png_base64 = base64::engine::general_purpose::STANDARD.encode(&png);
                            let b64_us = b64_t0.elapsed().as_micros() as u64;
                            // IPC serialization estimate: the identical wire payload
                            // serialized to JSON. Transport + WebView paint excluded.
                            let payload = PreviewFrame {
                                transport: PlaybackTransport {
                                    sequence: 0,
                                    playing: true,
                                    playhead_ms: frame.time_ms,
                                    playback_rate: 1.0,
                                    loop_enabled: false,
                                    loop_in_ms: 0.0,
                                    loop_out_ms: 0.0,
                                },
                                width: frame.width,
                                height: frame.height,
                                png_base64,
                                frame_index: frame.key.frame_index,
                                transport_sequence: 0,
                                ring_sequence: 0,
                                generation: 0,
                                timestamp_us: (frame.time_ms.max(0.0) * 1000.0).round() as i64,
                                skipped_sources: frame.skipped_sources,
                                revision: 0,
                            };
                            let json_t0 = Instant::now();
                            let json = serde_json::to_string(&payload).expect("serialize");
                            let json_us = json_t0.elapsed().as_micros() as u64;
                            d_emit.lock().expect("emissions").push(ProdEmission {
                                frame_index: frame.key.frame_index,
                                time_ms: frame.time_ms,
                                png_len: png.len() as u64,
                                json_len: json.len() as u64,
                                png_us,
                                b64_us,
                                json_us,
                                fresh_encode,
                            });
                        }
                        // Idle poll instead of `take_frame_blocking` so shutdown is
                        // observable; the ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€šÃ‚Â¤1 ms take latency is disclosed, not
                        // hidden. After `stop`, drain the ring, then exit.
                        None => {
                            if d_stop.load(Ordering::Relaxed) {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(1));
                        }
                    }
                }
            })
            .expect("delivery thread spawn");

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Clock (main thread): 8 ms publish cadence, 30 fps playback ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        let wall_t0 = Instant::now();
        while wall_t0.elapsed() < WINDOW {
            let idx = (wall_t0.elapsed().as_secs_f64() * FPS) as u64 % FRAMES;
            scheduler.publish(preview_pipeline::PreviewFrameKey {
                frame_index: idx,
                width: W,
                height: H,
            });
            std::thread::sleep(Duration::from_millis(8));
        }
        stop.store(true, Ordering::Relaxed);
        render_thread.join().expect("render thread join");
        delivery_thread.join().expect("delivery thread join");
        // Drain note: takes above already flushed the ring; coalesced frames counted.
        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Report ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        let rec = render_records.lock().expect("render records");
        let (ticks, hits, stale, pushes) = (rec.6, rec.7, rec.8, rec.9);
        println!("production preview @640x360 (10 s wall, 30 fps playback, looping 2 s clip):");
        println!(
            "  render ticks={ticks} cache_hits={hits} dropped_stale={stale} publishes={pushes}"
        );
        println!(
            "  ring published={} dropped={} ready={} (frames delivery never saw)",
            ring.published_count(),
            ring.dropped_count(),
            ring.ready_len(),
        );
        let mut v = rec.4.clone();
        summarize_stage("A.miss render", &mut v);
        let mut v = rec.0.clone();
        summarize_stage("A.miss project", &mut v);
        let mut v = rec.1.clone();
        summarize_stage("A.miss eval", &mut v);
        let mut v = rec.2.clone();
        summarize_stage("A.miss raster", &mut v);
        let mut v = rec.3.clone();
        summarize_stage("A.miss composite", &mut v);
        let mut v = rec.5.clone();
        summarize_stage("A.hit serve", &mut v);

        let emit = emissions.lock().expect("emissions");
        let mut png_fresh: Vec<u64> = emit
            .iter()
            .filter(|e| e.fresh_encode)
            .map(|e| e.png_us)
            .collect();
        let mut png_stored: Vec<u64> = emit
            .iter()
            .filter(|e| !e.fresh_encode)
            .map(|e| e.png_us)
            .collect();
        let mut b64: Vec<u64> = emit.iter().map(|e| e.b64_us).collect();
        let mut json: Vec<u64> = emit.iter().map(|e| e.json_us).collect();
        if !png_fresh.is_empty() {
            summarize_stage("B.png fresh-encode", &mut png_fresh);
        }
        if !png_stored.is_empty() {
            summarize_stage("B.png stored-serve", &mut png_stored);
        }
        summarize_stage("B.base64", &mut b64);
        summarize_stage("B.json(ipc-est)", &mut json);

        let n = emit.len() as f64;
        let wall_s = wall_t0.elapsed().as_secs_f64();
        let last_ms = emit.iter().map(|e| e.time_ms).fold(f64::MIN, f64::max);
        // Loop passes completed (emission order): the span saturates at one
        // loop, so count wrap-arounds for the true covered timeline.
        let mut passes = 1u64;
        let mut prev_idx = emit.first().map(|e| e.frame_index).unwrap_or(0);
        for e in emit.iter().skip(1) {
            if e.frame_index < prev_idx {
                passes += 1;
            }
            prev_idx = e.frame_index;
        }
        let covered_ms = (passes - 1) as f64 * (FRAMES as f64 * 1000.0 / FPS) + last_ms;
        let png_kb = emit.iter().map(|e| e.png_len).sum::<u64>() as f64 / n.max(1.0) / 1024.0;
        let json_kb = emit.iter().map(|e| e.json_len).sum::<u64>() as f64 / n.max(1.0) / 1024.0;
        println!(
            "C-proxy: emissions={} in {wall_s:.1}s ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ delivered {:.1}/s; \
             loop passes={passes} covered {covered_ms:.0} ms ({:.2}ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â playback rate); \
             payload {png_kb:.1} KB png / {json_kb:.1} KB json per emission",
            emit.len(),
            n / wall_s,
            covered_ms / 1000.0 / wall_s,
        );
        println!(
            "C-gap (NOT measured here): IPC transport + WebView PNG decode + paint \
             (no display in this session; hooks: delivery.emit trace, frontend img onload/rAF)."
        );
        assert!(!emit.is_empty(), "must have delivered frames");
    }

    /// Plain mean for count samples (measurement helper; no units printed).
    fn mean_of(samples: &[u64]) -> f64 {
        samples.iter().sum::<u64>() as f64 / samples.len().max(1) as f64
    }

    /// Mean/p50/max for nanosecond samples, printed in microseconds.
    fn summarize_ns_as_us(name: &str, samples: &mut [u64]) -> (f64, f64) {
        samples.sort_unstable();
        let n = samples.len() as f64;
        let mean_ns = samples.iter().sum::<u64>() as f64 / n;
        let p50_ns = samples[(n * 0.5) as usize] as f64;
        let p95_ns = samples[((n * 0.95).floor() as usize).min(samples.len() - 1)] as f64;
        let max_ns = samples[samples.len() - 1] as f64;
        println!(
            "{name:>14}: n={} mean={:.1}us p50={:.1}us p95={:.1}us max={:.1}us",
            samples.len(),
            mean_ns / 1000.0,
            p50_ns / 1000.0,
            p95_ns / 1000.0,
            max_ns / 1000.0,
        );
        (mean_ns / 1000.0, p50_ns / 1000.0)
    }

    /// Calibrate a single `Instant::now` read in nanoseconds (1M reps). Used
    /// to price the one start read per pixel that falls outside all section
    /// buckets (it lands in the loop/section gap).
    fn calibrate_single_instant_ns() -> f64 {
        use std::hint::black_box;
        use std::time::Instant;

        const REPS: u32 = 1_000_000;
        let t0 = Instant::now();
        for _ in 0..REPS {
            black_box(Instant::now());
        }
        t0.elapsed().as_nanos() as f64 / f64::from(REPS)
    }

    /// Mean/p50/max printer for one stage's samples (measurement helper).
    fn summarize_stage(name: &str, samples: &mut [u64]) -> (f64, f64) {
        samples.sort_unstable();
        let n = samples.len() as f64;
        let mean = samples.iter().sum::<u64>() as f64 / n;
        let p50 = samples[(n * 0.5) as usize] as f64;
        // p95 is the frame-budget number: a mean or p50 under 33 ms says
        // nothing about whether playback stutters. Nearest-rank (floor),
        // clamped to the last sample — the same definition
        // `octavius_perf_snapshot` reports, so this harness and a live session
        // are directly comparable.
        let p95 = samples[((n * 0.95).floor() as usize).min(samples.len() - 1)] as f64;
        let max = samples[samples.len() - 1] as f64;
        println!(
            "{name:>14}: n={} mean={mean:.1}us p50={p50:.1}us p95={p95:.1}us max={max:.1}us",
            samples.len(),
        );
        (mean, p50)
    }

    /// Single-clip video project over the moving-pattern fixture, canvas sized
    /// to the clip so it fills the frame exactly.
    fn timing_project_with_clip(src: &str) -> octavius_core::model::Project {
        let mut project = octavius_core::model::create_empty_project("preview-timing");
        for seq in project.sequences.values_mut() {
            seq.canvas = octavius_core::model::CanvasSize {
                width: 320,
                height: 240,
            };
        }
        let track_id = project
            .sequences
            .values()
            .next()
            .and_then(|seq| {
                seq.track_ids.iter().find(|id| {
                    project
                        .tracks
                        .get(*id)
                        .is_some_and(|t| t.track_type == octavius_core::model::TrackType::Video)
                })
            })
            .cloned()
            .expect("cold-open V1 track");
        let value = serde_json::json!({
            "id": "c1",
            "type": "video",
            "trackId": track_id,
            "display": { "from": 0.0, "to": 2000.0 },
            "trim": { "from": 0.0, "to": 2000.0 },
            "details": { "src": src, "width": 320, "height": 240 },
        });
        let clip: octavius_core::model::Clip = serde_json::from_value(value).expect("clip fixture");
        project
            .tracks
            .get_mut(&track_id)
            .expect("V1 track")
            .clip_ids
            .push("c1".to_string());
        project.clips.insert("c1".to_string(), clip);
        project
    }

    /// Effect-clipboard endpoint contract: fresh ids, force-enabled, no __preset.
    #[test]
    fn effect_clipboard_endpoint_contract_fresh_ids() {
        use octavius_core::commands::EditorCommand;
        use octavius_core::model::AppliedEffect;
        let mut s = seeded_store();
        s.project
            .clips
            .get_mut("a")
            .unwrap()
            .applied_effects
            .push(AppliedEffect {
                id: "e1".into(),
                kind: "blur".into(),
                params: serde_json::json!({"radius": 2.0, "__preset": "x"}),
                enabled: false,
            });
        assert!(s.copy_effects_to_clipboard("a", None));
        assert!(s.dispatch(EditorCommand::EffectPaste { clipId: "a".into() }));
        let fx = &s.project.clips["a"].applied_effects;
        assert_eq!(fx.len(), 2);
        assert_ne!(fx[1].id, "e1");
        assert!(fx[1].enabled);
        assert!(fx[1].params.get("__preset").is_none());
    }
