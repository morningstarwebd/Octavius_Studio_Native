use super::*;

use super::*;

    #[test]
    fn a_plain_resume_cannot_reclaim_a_wall_tab() {
        // The AwaitingHuman boundary, pinned without a browser: while a tab
        // holds some task's unrecovered wall, `session.resume` refuses and
        // names the verified path. The agent cannot end the human's exclusive
        // hold with a programmatic event — only fresh-perception evidence in
        // the verified resume moves the tab off Protected first.
        let mut manager = BrowserRuntimeManager::new();
        let task_id = manager
            .research_sessions
            .create("city skyline footage".to_string(), "duckduckgo".to_string());
        manager
            .research_sessions
            .get_mut(&task_id)
            .expect("task just created")
            .open_tab_for("tab-3", "https://walled.example/clip");
        // An ordinary inspecting tab resumes fine.
        assert_eq!(manager.refuse_wall_resume("tab-3"), None);
        assert_eq!(manager.refuse_wall_resume("tab-9"), None);
        // Protect it: now it is AwaitingHuman.
        manager
            .research_sessions
            .get_mut(&task_id)
            .expect("task just created")
            .protect_tab("tab-3");
        let refusal = manager
            .refuse_wall_resume("tab-3")
            .expect("a protected wall tab must refuse plain resume");
        assert!(
            refusal.contains(crate::browser::research_session::RESEARCH_WALL_PROTECTED),
            "refusal must carry the code: {refusal}"
        );
        assert!(
            refusal.contains("browser_research_resume"),
            "refusal must name the verified path: {refusal}"
        );
        assert!(
            refusal.contains(&task_id),
            "refusal must name the holding task: {refusal}"
        );
        // A second task's ordinary tab is unaffected by the first task's wall.
        let other = manager
            .research_sessions
            .create("forest footage".to_string(), "duckduckgo".to_string());
        manager
            .research_sessions
            .get_mut(&other)
            .expect("task just created")
            .open_tab_for("tab-4", "https://fine.example/clip");
        assert_eq!(manager.refuse_wall_resume("tab-4"), None);
    }

    /// The runtime no longer holds its own key list; it delegates to
    /// `chord_policy`. These assert the delegation is real and that a refusal
    /// names its reason (the old inline slice could not).
    #[test]
    fn the_runtime_delegates_key_validation_to_chord_policy() {
        assert!(validate_key_spec("Enter").is_ok());
        assert!(validate_key_spec("Ctrl+V").is_ok());
        assert!(validate_key_spec("F4").is_ok());

        let chrome = validate_key_spec("Ctrl+W").expect_err("Ctrl+W must be refused");
        assert!(chrome.contains("CHORD_DENIED_BROWSER_CHROME"), "got: {chrome}");
        assert!(chrome.contains("Ctrl+W"), "the refusal must name the key: {chrome}");

        let f5 = validate_key_spec("F5").expect_err("F5 must be refused");
        assert!(f5.contains("CHORD_DENIED_BROWSER_CHROME"), "got: {f5}");

        let unknown = validate_key_spec("Meta+Q").expect_err("an unknown chord must be refused");
        assert!(unknown.contains("KEY_NOT_ALLOWLISTED"), "got: {unknown}");

        // Every legacy key the old inline slice allowed still works, so no
        // currently-working call starts failing.
        for key in [
            "Enter", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
            "PageUp", "PageDown", "Home", "End",
        ] {
            assert!(validate_key_spec(key).is_ok(), "{key} must stay allowed");
        }
    }

    #[test]
    fn the_runtime_holds_no_key_list_of_its_own() {
        // If someone re-adds an inline allow-list the two fences drift, which is
        // the D7 duplication bug all over again.
        //
        // Matched on a *declaration*, not the bare name, and assembled at runtime
        // so this test does not itself contain the literal it is searching for.
        // Both of those details were found the hard way: a substring match fails
        // on the very string it is looking for.
        let source = include_str!("types.rs");
        let declaration = format!("const ALLOWED_{}", "PRESS_KEYS");
        assert!(
            !source.contains(&declaration),
            "runtime.rs must not declare its own key allow-list"
        );
        assert!(
            source.contains("chord_policy::denial_reason"),
            "runtime.rs must delegate to the single fence"
        );
    }

    #[test]
    fn the_scroll_bound_is_unchanged() {
        // Phase 1 must not silently relax or tighten the ±2000 bound.
        assert_eq!(MAX_SCROLL_DELTA, 2000.0);
    }

    #[test]
    fn permissions_module_is_gone() {
        // 1.9 deleted `browser/permissions.rs`: `create_authorization` /
        // `is_expired` had zero callers while `runtime.rs`'s
        // `authorize`/`consume_authorization` were the live path. Two expiry
        // predicates, one of them unreachable, is how they drift.
        assert!(
            !std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/browser/permissions.rs"))
                .exists(),
            "permissions.rs must be deleted"
        );
    }

    #[test]
    fn diagnostics_report_the_embedded_runtime_and_never_a_worker() {
        // This used to assert `diagnostics().is_empty()` — i.e. "with no worker,
        // there is nothing to report". That was a true statement about a code
        // path production never took, which is why the diagnostics command
        // returned an empty list while the browser was broken.
        //
        // The useful question is the opposite one: does the diagnostic describe
        // the browser that actually exists? The WebView2 runtime version is the
        // discriminator between "our call is wrong" and "the runtime is not
        // installed", and it answers without creating an environment.
        let lines = BrowserRuntimeManager::new().diagnostics();
        assert!(
            lines.iter().any(|line| line.starts_with("webview2-runtime")),
            "diagnostics must report the embedded runtime, got: {lines:?}",
        );
        assert!(
            lines.iter().any(|line| line.starts_with("embedded-session:")),
            "diagnostics must report the embedded session, got: {lines:?}",
        );
        for line in &lines {
            assert!(
                !line.contains("worker") && !line.contains("node"),
                "a worker diagnostic reappeared: {line}",
            );
        }
    }

    // --- C27: the two action lists --------------------------------------

    #[test]
    fn every_cursor_action_is_locked_out_on_ownership() {
        // The cursor moves the human's OS pointer. Dispatching that into a tab they
        // own would move their mouse without their permission, which is a worse
        // failure than the click it accompanies - so every command that moves the
        // cursor must already be refused by the ownership lockout.
        for action in CURSOR_ACTIONS {
            assert!(
                OWNERSHIP_LOCKOUT_ACTIONS.contains(action),
                "{action} moves the real cursor but is not covered by the ownership lockout",
            );
        }
    }

    #[test]
    fn the_cursor_only_moves_for_actions_that_have_a_point() {
        // `input.type` and `input.upload` take a ref but have no single box to
        // point at; `input.drag` has two. Pointing at one arbitrary end of a drag
        // would be a lie about where the action lands. `input.press` and
        // `input.scroll` act wherever the pointer already is, so moving it first
        // would misrepresent the target.
        for action in ["input.type", "input.upload", "input.drag", "input.press", "input.keyboard", "input.scroll"] {
            assert!(
                !CURSOR_ACTIONS.contains(&action),
                "{action} has no single target point and must not move the cursor",
            );
        }
    }

    #[test]
    fn the_cursor_path_does_not_also_press_the_mouse() {
        // The regression this guards: `cursor.rs` exposes BOTH `move_cursor_to` and
        // `click_at`. Calling `click_at` from the action path would put a real OS
        // click on the target AND let the worker dispatch a CDP click - a
        // double-click, which opens a word selection, follows a link, or submits
        // twice. Only the CDP dispatch may press the button.
        let source = include_str!("dispatch.rs");
        let body = source
            .split("fn prepare_cursor_embedded")
            .nth(1)
            .unwrap_or("");
        assert!(
            !body.is_empty(),
            "the cursor path this guard inspects no longer exists; repoint the guard",
        );
        assert!(
            !body.contains("click_at"),
            "the action path must move the cursor only; the click belongs to CDP",
        );
        assert!(
            body.contains("move_cursor_to"),
            "the action path should move the cursor through the OS path",
        );
    }

    #[test]
    fn the_probe_goes_through_the_embedded_transport() {
        // The worker probe had to mint its own `requestId` because the worker
        // multiplexed one stream for every command and correlated strictly on it
        // — a reused id would let the probe's reply satisfy the action's pending
        // call. That hazard does not exist here: the embedded transport is one
        // blocking CDP call per command, and `act()`'s awaited reply IS the
        // probe's reply.
        //
        // So the invariant worth pinning is the opposite one: the embedded probe
        // must call `act()` directly rather than inventing a request id for a
        // multiplexed protocol that is not there.
        let source = include_str!("dispatch.rs");
        let probe = source
            .split("fn probe_point_embedded")
            .nth(1)
            .and_then(|rest| rest.split("fn prepare_cursor_embedded").next())
            .unwrap_or("");
        assert!(
            !probe.is_empty(),
            "probe_point_embedded no longer exists; repoint the guard",
        );
        assert!(
            probe.contains("act::act("),
            "the probe must resolve its point through the embedded action path",
        );
        assert!(
            !probe.contains("Uuid::new_v4()"),
            "the embedded transport has no multiplexed stream, so a request id here is cargo cult",
        );
    }

    #[test]
    fn every_ref_taking_action_is_also_locked_out_on_ownership() {
        // If a command needs a ref but is not in the lockout list, the agent can
        // act on a tab the human is using. That is the single worst failure this
        // subsystem has, so the two lists are checked against each other rather
        // than trusted.
        for action in REF_TAKING_ACTIONS {
            assert!(
                OWNERSHIP_LOCKOUT_ACTIONS.contains(action),
                "{action} takes a ref but is not covered by the ownership lockout",
            );
        }
    }

    #[test]
    fn loopback_is_permitted_and_everything_else_still_has_to_be_https() {
        // The matrix both halves of this boundary must agree on. The worker half
        // is covered by the embedded transport's own multi-tab test (the worker
        // mirror of it retired with the Node worker in Phase 22);
        // it is asserted here as semantics rather than as the presence of a host
        // string, because a rejection list mentions the same words an allow list
        // does and a string-presence test passes happily on an inverted fence.
        for url in [
            "http://127.0.0.1:8080/",
            "https://127.0.0.1/",
            "http://localhost:3000/",
            "https://localhost/",
            "http://ip6-localhost/",
            "http://[::1]:8080/",
            "https://duckduckgo.com/",
        ] {
            assert!(
                validate_navigation_url(url).is_ok(),
                "{url} must be permitted: loopback is unreachable from the network, \
                 and https is the only scheme a routable host needs"
            );
        }

        for url in [
            "http://example.com/",          // routable, not https
            "http://10.0.0.5/",            // private range
            "https://192.168.1.1/",        // private range
            "https://172.20.0.1/",         // private range
            "https://0.0.0.0/",            // unspecified
            "javascript:alert(1)",         // script pseudo-url
            "file:///etc/passwd",          // local file
            "data:text/html,<h1>x</h1>",   // inline document
            "blob:https://example.com/x",  // blob pseudo-url
            "ftp://example.com/x",         // non-web scheme
            "",                            // empty
            "https://",                    // no host
        ] {
            assert!(
                validate_navigation_url(url).is_err(),
                "{url} must be refused: the SSRF fence is the whole point"
            );
        }
    }

    #[test]
    fn userinfo_cannot_launder_a_blocked_host_past_the_fence() {
        // The host that decides is the one after the `user@`, because that is the
        // one that gets connected to. Each case below is judged on that host, and
        // the IP-shaped text in the userinfo field must not launder anything in
        // either direction.
        //
        // Permitted: this connects to example.test, an ordinary https host. The
        // loopback-looking userinfo is inert.
        assert!(validate_navigation_url("https://127.0.0.1@example.test/").is_ok());
        // Refused: a private host hidden behind a friendly-looking userinfo.
        assert!(validate_navigation_url("https://example.test@10.0.0.5/").is_err());
        // Refused: loopback in userinfo cannot buy an `http:` exception for a
        // routable host.
        assert!(validate_navigation_url("http://127.0.0.1@example.test/").is_err());
    }

    #[test]
    fn the_lockout_covers_keyboard_scroll_navigation_and_download() {
        // These take no ref, but they are still input. A synthetic keypress into
        // a tab the human is typing in is as destructive as a synthetic click.
        for action in ["input.press", "input.keyboard", "input.scroll", "page.navigate", "download.request"] {
            assert!(OWNERSHIP_LOCKOUT_ACTIONS.contains(&action), "{action} is not locked out");
        }
    }

    #[test]
    fn the_lockout_does_not_cover_read_only_commands() {
        // `page.perceive` and the tab/session reads must keep working while the
        // human has the tab - a user asking "what am I looking at?" should get an
        // answer, not a refusal.
        for action in ["page.perceive", "tab.list", "session.status", "links", "page.source"] {
            assert!(
                !OWNERSHIP_LOCKOUT_ACTIONS.contains(&action),
                "{action} is read-only and must not be locked out",
            );
            assert!(!REF_TAKING_ACTIONS.contains(&action), "{action} takes no ref");
        }
    }

    #[test]
    fn the_ref_taking_list_covers_the_whole_v1_2_action_surface() {
        // The eleven ref-taking mutating tools from §0.B.2 / §5.5. A new
        // capability that takes a ref and is not here would sail past the
        // pageStateId requirement entirely.
        for action in [
            "input.click", "input.act", "input.doubleClick", "input.type", "input.hover",
            "input.select", "input.check", "input.radio", "input.slider", "input.setDate",
            "input.upload", "input.drag",
        ] {
            assert!(REF_TAKING_ACTIONS.contains(&action), "{action} is missing from the ref-taking list");
        }
    }

    #[test]
    fn the_two_lists_have_no_duplicates() {
        for (name, list) in [("REF_TAKING_ACTIONS", REF_TAKING_ACTIONS), ("OWNERSHIP_LOCKOUT_ACTIONS", OWNERSHIP_LOCKOUT_ACTIONS)] {
            let mut sorted = list.to_vec();
            sorted.sort_unstable();
            let count = sorted.len();
            sorted.dedup();
            assert_eq!(sorted.len(), count, "{name} contains a duplicate");
        }
    }

    // --- C27: D5, the regression this phase exists for --------------------

    #[test]
    fn trust_and_diff_survive_the_boundary() {
        // D5: `BrowserObservation` had seventeen wire fields against fourteen
        // declared, and Rust silently DROPPED `trust` and `delta`. Nothing failed,
        // because a field you do not declare is not an error - it is just gone.
        // The tag that says "this is untrusted web content" never reached the part
        // of the app that would have displayed it.
        //
        // The model is a typed value now, so this asserts the two fields exist on
        // the type at all, and that a wire model missing `trust` is refused rather
        // than half-read.
        let mut model = super::super::perception::model::PageModel::default();
        model.diff = Some(super::super::perception::model::PageDiff {
            added: vec!["e1".into()],
            ..Default::default()
        });
        let wire = serde_json::to_value(&model).unwrap();
        assert!(wire.get("trust").is_some(), "trust did not survive serialisation");
        assert!(wire.get("diff").is_some(), "diff did not survive serialisation");
        let back: super::super::perception::model::PageModel =
            serde_json::from_value(wire).unwrap();
        assert_eq!(back.trust, super::super::perception::model::Trust::tag());
        assert!(back.diff.is_some());

        // A model with no `trust` is a hard failure, not a default.
        let mut without = serde_json::to_value(model).unwrap();
        without.as_object_mut().unwrap().remove("trust");
        assert!(serde_json::from_value::<super::super::perception::model::PageModel>(without).is_err());
    }

    // --- C27: the authorization binding ----------------------------------

    #[test]
    fn a_binding_carries_a_frame_and_a_fingerprint() {
        // A token bound to nothing but a ref string is the pre-Phase-2 situation
        // wearing a new struct: after a re-render the ref points somewhere else
        // and the token authorises whatever is there.
        let manager = BrowserRuntimeManager::new();
        let _ = &manager;
        // The fields exist and default empty rather than being absent, so a token
        // minted before a perceive is still well formed.
        let binding = AuthorizationBinding {
            session_id: "s".into(),
            tab_id: "t".into(),
            page_state_id: "page-0".into(),
            origin: "https://x".into(),
            action_type: "click".into(),
            target_id: "e1".into(),
            frame_id: String::new(),
            fingerprint: String::new(),
            expires_at_ms: 0,
            used: false,
        };
        assert!(binding.frame_id.is_empty());
        assert!(binding.fingerprint.is_empty());
    }

    #[test]
    fn the_manager_starts_with_an_empty_model_cache() {
        let manager = BrowserRuntimeManager::new();
        // No perceive has happened, so there is no model and any action would need
        // a fresh one. Asserted through the public path that answers it.
        assert!(manager.models.requires_fresh_observation("t1", "page-0"));
    }