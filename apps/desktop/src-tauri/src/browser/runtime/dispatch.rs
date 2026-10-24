use std::collections::HashMap;
use std::path::PathBuf;
use crate::ai::trace::ai_trace;

use super::types::*;

impl BrowserRuntimeManager {
    pub fn request_embedded(
        &mut self,
        mut command: serde_json::Value,
        host: &crate::browser::host::BrowserHost,
        app: &tauri::AppHandle,
    ) -> Result<serde_json::Value, String> {
        if !host.is_live() {
            // Split bootstrap: the browser can be visible (HWND attached) while
            // CDP is still converging. Agent calls wait for control readiness
            // here instead of failing on a browser the human already sees; a
            // browser that was never opened still fails fast below.
            if host.has_window() {
                host.wait_cdp_live(std::time::Duration::from_secs(30))?;
            } else {
                return Err(format!(
                    "{}: the embedded browser is not running",
                    crate::browser::host::HOST_UNAVAILABLE
                ));
            }
        }
        let command_type = command
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let user_origin = command.get("origin").and_then(|value| value.as_str()) == Some("user");
        // Phase 7: a promoted human action becomes ownership BEFORE the gate
        // runs, so the very command that raced the person's click is refused
        // rather than served on their tab.
        self.apply_human_takeover(host, app);
        // And the agent's own command arms the suppression window, so any
        // synthetic input it produces cannot be read back as a human's.
        if !user_origin {
            host.note_agent_action();
        }
        self.gate_command(&mut command, &command_type)?;
        // WHO IS ASKING, and what it buys them.
        //
        // A user click and an agent click can be the same CDP method, so ranking
        // by method alone cannot honour "user input takes priority" — they would
        // be admitted identically. The initiator therefore raises a floor for the
        // duration of its own command, and the floor is scoped by a guard, so a
        // command that fails cannot leave the browser treating every later agent
        // request as a human's.
        //
        // `origin` is not inferred from the command's shape: a navigation is a
        // navigation whoever asked for it. The chrome sends `user` explicitly,
        // and the absence of the field means agent, so every existing caller is
        // unchanged.
        let _origin_guard = match command
            .get("origin")
            .and_then(|value| value.as_str())
        {
            Some("user") => Some(host.admission_floor(crate::browser::dispatch::Priority::User)),
            _ => None,
        };
        // The embedded session id binds authorization tokens the way the
        // worker's session id does. Minted once, kept for the process.
        let session_id = self.embedded_session_id();
        self.status.session_id = Some(session_id.clone());
        self.status.surface_id = Some(
            command
                .get("tabId")
                .or_else(|| command.get("tab_id"))
                .and_then(|value| value.as_str())
                .map(str::to_string)
                .or_else(|| host.active_tab_id())
                .unwrap_or_default(),
        );
        self.status.running = true;
        let request_id = uuid::Uuid::new_v4().to_string();
        let request_url = command
            .get("url")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        command["requestId"] = serde_json::Value::String(request_id.clone());
        command["sessionId"] = serde_json::Value::String(session_id);
        let cursor_report = self.prepare_cursor_embedded(host, app, &command_type, &command)?;
        let response = self.dispatch_embedded(command, host, app)?;
        self.post_response(response, cursor_report, request_url)
    }

    pub(crate) fn transport_context(
        &mut self,
        host: &crate::browser::host::BrowserHost,
        tab: Option<&str>,
    ) -> crate::browser::embedded::TransportContext {
        let tab_id = tab
            .map(str::to_string)
            .or_else(|| host.active_tab_id())
            .unwrap_or_default();
        let owner = self.embedded_owner(&tab_id);
        let reason = match owner {
            crate::browser::perception::model::Owner::None => "nobody is driving".to_string(),
            crate::browser::perception::model::Owner::Agent => "agent initiated".to_string(),
            crate::browser::perception::model::Owner::User => "user took control".to_string(),
            crate::browser::perception::model::Owner::Paused => "session paused".to_string(),
        };
        crate::browser::embedded::TransportContext::new(
            self.embedded_session_id(),
            tab_id,
            owner,
            reason,
        )
    }

    /// Route one gated command to the embedded transport.
    pub(crate) fn dispatch_embedded(
        &mut self,
        command: serde_json::Value,
        host: &crate::browser::host::BrowserHost,
        app: &tauri::AppHandle,
    ) -> Result<serde_json::Value, String> {
        let command_type = command
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let tab = command
            .get("tabId")
            .or_else(|| command.get("tab_id"))
            .and_then(|value| value.as_str())
            .map(str::to_string);
        let transport = crate::browser::embedded::EmbeddedTransport::new(host, app);
        let context = self.transport_context(host, tab.as_deref());
        match command_type.as_str() {
            "page.perceive" => {
                let level = command
                    .get("level")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(2) as u8;
                let intent = command
                    .get("intent")
                    .and_then(|value| value.as_str())
                    .map(str::to_string);
                let model =
                    transport.perceive(&mut self.models, &context, tab.as_deref(), level, intent)?;
                Ok(crate::browser::embedded::EmbeddedTransport::perceive_response(&model))
            }
            "page.observe" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(crate::browser::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "page.navigate" => {
                let url = command
                    .get("url")
                    .and_then(|value| value.as_str())
                    .ok_or("NAVIGATION_FAILED")?;
                let model = transport.navigate(
                    &mut self.models,
                    &context,
                    tab.as_deref(),
                    url,
                )?;
                let observation = crate::browser::embedded::legacy_observation(
                    &model,
                    &tab
                        .clone()
                        .or_else(|| host.active_tab_id())
                        .unwrap_or_default(),
                );
                Ok(crate::browser::embedded::EmbeddedTransport::observation_and_model(
                    &observation,
                    &model,
                ))
            }
            "page.back" => {
                let model = transport.back(&mut self.models, &context, tab.as_deref())?;
                Ok(self.embedded_observation_response(host, &model, tab.as_deref()))
            }
            "page.forward" => {
                let model = transport.forward(&mut self.models, &context, tab.as_deref())?;
                Ok(self.embedded_observation_response(host, &model, tab.as_deref()))
            }
            "page.reload" => {
                let model = transport.reload(&mut self.models, &context, tab.as_deref())?;
                Ok(self.embedded_observation_response(host, &model, tab.as_deref()))
            }
            "page.source" => {
                let source = transport.source(tab.as_deref())?;
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(crate::browser::embedded::EmbeddedTransport::extraction_response(
                    &observation,
                    "source",
                    source,
                ))
            }
            "page.links" => {
                let links = transport.links(tab.as_deref())?;
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(crate::browser::embedded::EmbeddedTransport::extraction_response(
                    &observation,
                    "links",
                    links,
                ))
            }
            "input.point" => crate::browser::act::act(host, app, &mut self.models, &context, &command),
            "input.click" | "input.act" | "input.doubleClick" | "input.hover" | "input.type"
            | "input.press" | "input.keyboard" | "input.scroll" | "input.select" | "input.check"
            | "input.radio" | "input.slider" | "input.setDate" | "input.upload" | "input.drag" => {
                crate::browser::act::act(host, app, &mut self.models, &context, &command)
            }
            "tab.create" => {
                let url = command
                    .get("url")
                    .and_then(|value| value.as_str());
                transport.create_tab(url)?;
                let observation =
                    transport.observe(&mut self.models, &context, None)?;
                Ok(crate::browser::embedded::EmbeddedTransport::tabs_response(
                    &observation,
                    &transport.tab_ids(),
                ))
            }
            "tab.list" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(crate::browser::embedded::EmbeddedTransport::tabs_response(
                    &observation,
                    &transport.tab_ids(),
                ))
            }
            "tab.switch" => {
                let id = command
                    .get("tab_id")
                    .or_else(|| command.get("tabId"))
                    .and_then(|value| value.as_str())
                    .ok_or("TAB_NOT_FOUND: tab.switch needs a tab id")?;
                transport.switch_tab(id)?;
                let observation =
                    transport.observe(&mut self.models, &context, Some(id))?;
                Ok(crate::browser::embedded::EmbeddedTransport::tabs_response(
                    &observation,
                    &transport.tab_ids(),
                ))
            }
            "tab.close" => {
                let id = command
                    .get("tab_id")
                    .or_else(|| command.get("tabId"))
                    .and_then(|value| value.as_str())
                    .ok_or("TAB_NOT_FOUND: tab.close needs a tab id")?;
                let tabs = transport.close_tab(id)?;
                self.embedded_owners.remove(id);
                // The cached models describe a window that no longer exists.
                // Leaving them means a re-created `tab-N`… `tab-N` ids are
                // monotonic so it cannot be reused, but the ring is a
                // per-tab cache and a dead tab must not keep one.
                self.models.forget(id);
                let ids: Vec<String> = tabs.iter().map(|tab| tab.id.clone()).collect();
                if ids.is_empty() {
                    // No tabs left: there is no page to observe. A null
                    // observation clears the status (see `post_response`)
                    // rather than leaving it pointing at a closed tab.
                    Ok(serde_json::json!({ "observation": null, "tabs": [] }))
                } else {
                    let observation =
                        transport.observe(&mut self.models, &context, None)?;
                    Ok(crate::browser::embedded::EmbeddedTransport::tabs_response(&observation, &ids))
                }
            }
// `session.take_control` and `session.pause` differ in what they leave
                // behind: a takeover hands the tab to the HUMAN, a pause only
                // stops the agent. Both previously stored `Owner::User`, which
                // made a pause indistinguishable from a takeover in the UI and
                // in every downstream message.
                //
                // Both honor an explicit `tabId`. Only the active tab was
                // addressable before, so a takeover during multi-source
                // research froze whichever tab happened to be active rather
                // than the wall the agent had actually hit.
                "session.take_control" | "session.pause" => {
                    let owner = if command_type == "session.take_control" {
                        crate::browser::perception::model::Owner::User
                    } else {
                        crate::browser::perception::model::Owner::Paused
                    };
                    let target = command
                        .get("tabId")
                        .or_else(|| command.get("tab_id"))
                        .and_then(|value| value.as_str())
                        .map(str::to_string)
                        .or_else(|| host.active_tab_id())
                        .ok_or_else(|| {
                            format!("{}: no embedded tab", crate::browser::host::HOST_UNAVAILABLE)
                        })?;
                    self.embedded_owners.insert(target.clone(), owner);
                    let context = self.transport_context(host, Some(target.as_str()));
                    let observation =
                        transport.observe(&mut self.models, &context, Some(target.as_str()))?;
                    Ok(crate::browser::embedded::EmbeddedTransport::observation_response(&observation))
                }
                "session.resume" => {
                    let active = command
                        .get("tabId")
                        .or_else(|| command.get("tab_id"))
                        .and_then(|value| value.as_str())
                        .map(str::to_string)
                        .or_else(|| host.active_tab_id())
                        .ok_or_else(|| {
                            format!("{}: no embedded tab", crate::browser::host::HOST_UNAVAILABLE)
                        })?;
                // A research wall tab is AwaitingHuman: ownership returns
                // through the verified resume only, never through a plain
                // resume on trust. Without this, the agent could reclaim a
                // challenge tab mid-takeover and act on it while the human is
                // solving it — ending the human's exclusive hold with a
                // programmatic event and no user confirmation.
                if let Some(refusal) = self.refuse_wall_resume(&active) {
                    return Err(refusal);
                }
                // The refs do not need an artificial epoch bump here: the
                // state id is content-derived, so anything the human changed
                // while holding the tab already reads as STALE_PAGE. What
                // resume must do is hand ownership back and drop the cached
                // models that describe the pre-human page.
                self.embedded_owners
                    .insert(active.clone(), crate::browser::perception::model::Owner::Agent);
                self.models.forget(&active);
                let context = self.transport_context(host, Some(active.as_str()));
                let observation =
                    transport.observe(&mut self.models, &context, Some(active.as_str()))?;
                Ok(crate::browser::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "session.open" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(crate::browser::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "session.close" => {
                // Hide, never destroy: closing the session parks the browser
                // exactly the way a React unmount does. The teardown itself
                // stays an explicit destroy.
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(crate::browser::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "session.status" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(crate::browser::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "download.request" => {
                let url = command
                    .get("url")
                    .and_then(|value| value.as_str())
                    .ok_or("DOWNLOAD_FAILED: download.request needs a url")?;
                let filename = command
                    .get("filename")
                    .and_then(|value| value.as_str());
                let download = self.download_request_embedded(host, app, tab.as_deref(), url, filename)?;
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                let mut response = crate::browser::embedded::EmbeddedTransport::observation_response(&observation);
                if let Some(object) = response.as_object_mut() {
                    object.insert("download".to_string(), download);
                }
                Ok(response)
            }
            "download.status" => {
                let id = command
                    .get("download_id")
                    .or_else(|| command.get("downloadId"))
                    .and_then(|value| value.as_str())
                    .unwrap_or_default();
                // The native registry is the authority: it carries the
                // engine's real state, byte counts and destination. The
                // legacy ledger is consulted only for an id the registry
                // never saw (an older session), so a completed native download
                // is never misreported as merely "pending".
                let record = host
                    .downloads_snapshot()
                    .into_iter()
                    .rev()
                    .find(|entry| entry.id == id)
                    .map(|entry| {
                        serde_json::json!({
                            "id": entry.id,
                            "filename": entry.filename,
                            "status": match entry.state {
                                crate::browser::events::DownloadState::Completed => "complete",
                                crate::browser::events::DownloadState::Interrupted => "failed",
                                crate::browser::events::DownloadState::InProgress => "pending",
                            },
                            "url": entry.url,
                            "path": entry.path,
                            "bytesReceived": entry.bytes_received,
                            "totalBytes": entry.total_bytes,
                        })
                    })
                    .or_else(|| {
                        self.downloads.get(&id.to_string()).cloned().map(|filename| {
                            let status = if crate::browser::downloads::newest_download(
                                self.download_root(),
                                &filename,
                            )
                            .is_ok()
                            {
                                "complete"
                            } else {
                                "pending"
                            };
                            serde_json::json!({
                                "id": id,
                                "filename": filename,
                                "status": status,
                                "url": self.download_sources.get(&id.to_string()),
                            })
                        })
                    });
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                let mut response = crate::browser::embedded::EmbeddedTransport::observation_response(&observation);
                if let Some(object) = response.as_object_mut() {
                    object.insert(
                        "download".to_string(),
                        record.unwrap_or(serde_json::Value::Null),
                    );
                }
                Ok(response)
            }
            other => Err(format!("ACTION_NOT_ALLOWED: unsupported browser operation {other}")),
        }
    }

    /// `{observation, model}` for a navigation-class command, naming the tab
    /// the model actually describes.
    pub(crate) fn embedded_observation_response(
        &self,
        host: &crate::browser::host::BrowserHost,
        model: &crate::browser::perception::model::PageModel,
        tab: Option<&str>,
    ) -> serde_json::Value {
        let wanted = tab
            .map(str::to_string)
            .or_else(|| host.active_tab_id())
            .unwrap_or_default();
        let observation = crate::browser::embedded::legacy_observation(model, &wanted);
        crate::browser::embedded::EmbeddedTransport::observation_and_model(&observation, model)
    }

    /// Download a URL through the embedded browser, using the native pipeline.
    ///
    /// WebView2 exposes no "download this URL" call: a download is raised by a
    /// navigation whose response is a file, and intercepted by the
    /// `DownloadStarting` subscription (see [`super::events`]). So this navigates
    /// the target tab — the same thing a person does by clicking a media link,
    /// and the reason the page is not lost when the download begins.
    ///
    /// There is no throwaway tab, no filesystem watching and no guessing which
    /// file on disk was the one. The destination is set before the bytes arrive
    /// and progress comes from the engine's own `StateChanged` events.
    pub(crate) fn download_request_embedded(
        &mut self,
        host: &crate::browser::host::BrowserHost,
        app: &tauri::AppHandle,
        tab: Option<&str>,
        url: &str,
        filename: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let before: std::collections::HashSet<String> = host
            .downloads_snapshot()
            .into_iter()
            .map(|record| record.id)
            .collect();
        host.navigate(app, tab, url)
            .map_err(|error| format!("DOWNLOAD_FAILED: {error}"))?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut announced = false;
        loop {
            let newest = host
                .downloads_snapshot()
                .into_iter()
                .rev()
                .find(|record| !before.contains(&record.id));
            if let Some(record) = newest {
                if !announced {
                    announced = true;
                    emit_download_event(app, "started", &record);
                }
                match record.state {
                    crate::browser::events::DownloadState::Completed => {
                        let name = filename
                            .map(str::to_string)
                            .unwrap_or_else(|| record.filename.clone());
                        self.downloads.insert(record.id.clone(), name.clone());
                        self.download_sources
                            .insert(record.id.clone(), record.url.clone());
                        emit_download_event(app, "completed", &record);
                        return Ok(serde_json::json!({
                            "id": record.id,
                            "filename": name,
                            "path": record.path,
                            "status": "complete",
                            "url": record.url,
                            "bytes": record.bytes_received,
                        }));
                    }
                    crate::browser::events::DownloadState::Interrupted => {
                        emit_download_event(app, "failed", &record);
                        return Err(format!(
                            "DOWNLOAD_FAILED: {}",
                            record.error.clone().unwrap_or_else(|| format!(
                                "{} was interrupted",
                                record.filename
                            ))
                        ));
                    }
                    crate::browser::events::DownloadState::InProgress => {
                        emit_download_event(app, "progress", &record);
                    }
                }
            }
            if std::time::Instant::now() > deadline {
                return Err(format!(
                    "DOWNLOAD_FAILED: no download started for {url} within 30s"
                ));
            }
            // A Stop during the wait must unwind here, not after the deadline.
            if !crate::browser::dispatch::cancellable_sleep(
                &host.cancellation(),
                std::time::Duration::from_millis(100),
            ) {
                return Err(
                    "ACTION_CANCELLED: the download wait was stopped by the user".to_string(),
                );
            }
        }
    }

    /// Status for the embedded browser: running, sessioned, and observed.
    ///
    /// `octavius_browser_open` and `octavius_browser_status` answer from here
    /// when the host is live, so the agent never sees a worker-shaped status
    /// for an embedded browser.
    pub fn embedded_status(&mut self, host: &crate::browser::host::BrowserHost) -> BrowserStatus {
        let session_id = self.embedded_session_id();
        self.status.running = true;
        self.status.session_id = Some(session_id);
        self.status.surface_id = host.active_tab_id();
        self.status.cdp_url = None;
        self.status.browser_instance_id = Some("embedded-webview2".to_string());
        self.status.clone()
    }

    /// Probe the target point through the embedded transport and move the real
    /// OS cursor onto it. A failure is a fallback, never a refusal.
    ///
    /// The embedded transport has no multiplexed request stream — there is one
    /// blocking CDP call per command — so unlike the deleted worker probe there
    /// is no `requestId` to mint, and no way for a probe reply to be mistaken
    /// for the action's reply. That is a property of the transport, not a
    /// simplification: `act()` is awaited synchronously and its reply is the
    /// probe's reply.
    pub(crate) fn probe_point_embedded(
        &mut self,
        host: &crate::browser::host::BrowserHost,
        app: &tauri::AppHandle,
        command: &serde_json::Value,
    ) -> Result<(f64, f64), String> {
        let r#ref = command
            .get("ref")
            .or_else(|| command.get("element_id"))
            .or_else(|| command.get("elementId"))
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if r#ref.is_empty() {
            return Err("ELEMENT_NOT_FOUND: no ref to point at".into());
        }
        let tab = command
            .get("tabId")
            .or_else(|| command.get("tab_id"))
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .or_else(|| host.active_tab_id());
        let context = self.transport_context(host, tab.as_deref());
        let mut probe = serde_json::json!({ "type": "input.point", "ref": r#ref });
        if let Some(tab) = tab {
            probe["tabId"] = serde_json::Value::String(tab);
        }
        let response = crate::browser::act::act(host, app, &mut self.models, &context, &probe)
            .map_err(|_| "ELEMENT_NOT_FOUND: probe failed".to_string())?;
        let point = response.get("point").ok_or("ELEMENT_NOT_FOUND: no point in probe reply")?;
        let x = point.get("cssX").and_then(|value| value.as_f64()).ok_or("ELEMENT_NOT_FOUND")?;
        let y = point.get("cssY").and_then(|value| value.as_f64()).ok_or("ELEMENT_NOT_FOUND")?;
        if !x.is_finite() || !y.is_finite() {
            return Err("ELEMENT_NOT_FOUND: probe returned a non-finite point".into());
        }
        Ok((x, y))
    }

    /// The cursor move for the embedded path: the ONLY cursor path.
    ///
    /// A worker-shaped twin used to sit next to this one and it was the one the
    /// legacy transport called. With the worker gone there is one action path,
    /// one cursor path, and one probe — so the "does the cursor also press the
    /// mouse" question has a single place to be wrong in.
    pub(crate) fn prepare_cursor_embedded(
        &mut self,
        host: &crate::browser::host::BrowserHost,
        app: &tauri::AppHandle,
        command_type: &str,
        command: &serde_json::Value,
    ) -> Result<Option<crate::browser::cursor::CursorReport>, String> {
        if !CURSOR_ACTIONS.contains(&command_type) {
            return Ok(None);
        }
        #[cfg(windows)]
        {
            let Some(child) = host.active_child_handle() else {
                return Ok(Some(crate::browser::cursor::CursorReport::fallback_unattributed()));
            };
            let dpi = crate::browser::cursor::dpi_for_window(child);
            let origin = crate::browser::cursor::client_origin(child);
            let Ok((css_x, css_y)) = self.probe_point_embedded(host, app, command) else {
                return Ok(Some(crate::browser::cursor::CursorReport::fallback_unattributed()));
            };
            let (screen_x, screen_y) =
                crate::browser::cursor::client_to_screen(css_x, css_y, dpi.dpi(), origin);
            match crate::browser::cursor::move_cursor_to(
                child,
                crate::browser::perception::model::Owner::Agent,
                screen_x,
                screen_y,
                CURSOR_STEPS,
                CURSOR_STEP_DELAY_MS,
            ) {
                Ok(()) => Ok(Some(crate::browser::cursor::CursorReport {
                    cursor: "os",
                    cursor_fallback_reason: None,
                    screen_point: Some(crate::browser::cursor::ScreenPoint {
                        x: screen_x,
                        y: screen_y,
                    }),
                    dpi: Some(crate::browser::cursor::DpiReport {
                        value: dpi.dpi(),
                        measured: dpi.is_measured(),
                    }),
                })),
                Err(error) if !error.is_fallback() => Err(format!(
                    "{}: the visible cursor refused to move, and input may not be \
                     dispatched into a tab you do not own.",
                    error.code()
                )),
                Err(error) => Ok(Some(crate::browser::cursor::CursorReport {
                    cursor: "cdp-fallback",
                    cursor_fallback_reason: Some(error.code()),
                    screen_point: None,
                    dpi: None,
                })),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (host, app, command_type, command);
            Ok(Some(crate::browser::cursor::CursorReport::fallback_unattributed()))
        }
    }

}
