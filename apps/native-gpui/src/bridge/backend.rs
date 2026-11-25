//! Backend-facing methods of `EngineBridge`, split out to keep `bridge.rs`
//! inside the repository line limit. A child module can access the parent
//! module's private fields, so the Store remains owned by one entity.

use super::EngineBridge;
use crate::backend::{self, frames, ImportedMedia};
use gpui::{Context, PathPromptOptions};
use std::path::PathBuf;

impl EngineBridge {

    /// Latest backend outcome, surfaced as a toast by the shell.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn clear_notice(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        cx.notify();
    }

    pub fn preview_frame(&self) -> Option<&frames::PreviewFrame> {
        self.preview_frame.as_ref()
    }

    /// Import one native file through the backend connector.
    pub fn import_media_file(
        &mut self,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) -> Result<ImportedMedia, String> {
        let result = {
            let mut guard = self.store.lock();
            backend::import_media_file(&mut guard, &path)
        };
        match result {
            Ok(imported) => {
                self.notice = Some(format!("Imported {}", imported.name));
                self.refresh_from_store();
                self.refresh_preview(cx);
                cx.notify();
                Ok(imported)
            }
            Err(error) => {
                self.notice = Some(error.clone());
                cx.notify();
                Err(error)
            }
        }
    }

    /// Open the native file picker and import every selected file. A cancelled
    /// picker is a normal outcome, not an error.
    pub fn prompt_and_import_media(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Import media".into()),
        });
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
            match receiver.await {
                Ok(Ok(Some(paths))) => {
                    for path in paths {
                        this.update(&mut cx, |bridge, cx| {
                            let _ = bridge.import_media_file(path, cx);
                        })
                        .ok();
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    this.update(&mut cx, |bridge, cx| {
                        bridge.notice = Some(format!("File picker failed: {error}"));
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(&mut cx, |bridge, cx| {
                        bridge.notice = Some(format!("File picker failed: {error}"));
                        cx.notify();
                    })
                    .ok();
                }
            }
            }
        })
        .detach();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) -> bool {
        let applied = self.store.lock().undo();
        if applied {
            self.notice = Some("Undo".to_string());
        }
        self.refresh_from_store();
        self.refresh_preview(cx);
        cx.notify();
        applied
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) -> bool {
        let applied = self.store.lock().redo();
        if applied {
            self.notice = Some("Redo".to_string());
        }
        self.refresh_from_store();
        self.refresh_preview(cx);
        cx.notify();
        applied
    }

    /// Save the authoritative project through a native save dialog.
    pub fn prompt_and_save_project(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_new_path(&std::env::temp_dir(), Some("project.octavius"));
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
            match receiver.await {
                Ok(Ok(Some(path))) => {
                    this.update(&mut cx, |bridge, cx| {
                        bridge.notice = match backend::save_project(&bridge.store.lock(), &path) {
                            Ok(()) => Some(format!("Saved {}", path.display())),
                            Err(error) => Some(error),
                        };
                        cx.notify();
                    })
                    .ok();
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    this.update(&mut cx, |bridge, cx| {
                        bridge.notice = Some(format!("Save dialog failed: {error}"));
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(&mut cx, |bridge, cx| {
                        bridge.notice = Some(format!("Save dialog failed: {error}"));
                        cx.notify();
                    })
                    .ok();
                }
            }
            }
        })
        .detach();
    }

    /// Load a project through a native open dialog.
    pub fn prompt_and_load_project(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open project".into()),
        });
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
            match receiver.await {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        this.update(&mut cx, |bridge, cx| {
                            let result = {
                                let mut guard = bridge.store.lock();
                                backend::load_project(&mut guard, &path)
                            };
                            bridge.notice = match result {
                                Ok(()) => {
                                    bridge.refresh_from_store();
                                    bridge.refresh_preview(cx);
                                    Some(format!("Opened {}", path.display()))
                                }
                                Err(error) => Some(error),
                            };
                            cx.notify();
                        })
                        .ok();
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    this.update(&mut cx, |bridge, cx| {
                        bridge.notice = Some(format!("Open dialog failed: {error}"));
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(&mut cx, |bridge, cx| {
                        bridge.notice = Some(format!("Open dialog failed: {error}"));
                        cx.notify();
                    })
                    .ok();
                }
            }
            }
        })
        .detach();
    }

    fn refresh_from_store(&mut self) {
        let guard = self.store.lock();
        self.playhead_ms = guard.project.ui.playhead_time;
        self.playing = guard.project.ui.is_playing;
        self.revision = guard.revision();
        self.changed = guard.last_changed().to_vec();
    }

    /// Refresh the Program Monitor still when the clip/time under the playhead
    /// changes. Decoding runs on the background executor; render never blocks.
    pub fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        let source = {
            let guard = self.store.lock();
            backend::source_at_playhead(&guard, guard.project.ui.playhead_time)
        };
        let current_key = self.preview_frame.as_ref().map(|frame| frame.key.clone());
        if source.as_ref().map(|source| source.key.clone()) == current_key {
            return;
        }
        if self.preview_in_flight {
            return;
        }
        let Some(source) = source else {
            self.preview_frame = None;
            cx.notify();
            return;
        };
        self.preview_in_flight = true;
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
            let frame = cx
                .background_executor()
                .spawn(async move { frames::extract_frame(&source) })
                .await;
            this.update(&mut cx, |bridge, cx| {
                bridge.preview_in_flight = false;
                match frame {
                    Ok(frame) => bridge.preview_frame = Some(frame),
                    Err(error) => {
                        bridge.preview_frame = None;
                        bridge.notice = Some(error);
                    }
                }
                cx.notify();
            })
            .ok();
            }
        })
        .detach();
    }

}

