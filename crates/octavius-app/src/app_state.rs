//! Top-level application state — owns project + media + playback + export.
//!
//! The single clock/state truth: editing flows through `dispatch()` →
//! `EngineStore` reducer → `snapshot_bridge::engine_snapshot()` → the native
//! `Player` (preview) and `ExportManager` (export) receive the SAME snapshot.

use octavius_core::commands::EditorCommand;
use octavius_core::model::EditorProject;
use octavius_core::EngineStore;
use octavius_playback::engine::{Player, PlayerConfig};
use octavius_project::app_data::AppData;
use octavius_project::octproj::{OctProj, OctProjError};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;

use crate::snapshot_bridge::{preview_effect, engine_snapshot, PreviewEffect};

#[derive(Debug, Error)]
pub enum AppError {
    #[error("project error: {0}")]
    Project(#[from] OctProjError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("media: {0}")]
    Media(String),
    #[error("no project open")]
    NoProject,
    #[error("command: {0}")]
    Command(#[from] octavius_core::commands::CommandError),
}

/// The command layer reports an outcome the UI can react to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UiHint {
    Nothing,
    PlayheadChanged,
    ContentChanged,
    SelectionChanged,
}

pub struct AppState {
    pub app_data: AppData,
    pub engine: Option<Arc<EngineStore>>,
    pub current_project_path: Option<PathBuf>,
    pub player: Arc<Player>,
    pub recent_files: Vec<PathBuf>,
}

impl AppState {
    pub fn new() -> Result<Self, AppError> {
        let app_data = AppData::init().map_err(|e| AppError::Media(e.to_string()))?;
        let paths = app_data.paths.clone();
        let player = Player::start(PlayerConfig {
            assets_dir: paths.assets.clone(),
            font_cache_dir: paths.fonts.clone(),
            max_preview_dimension: 1280,
            frame_cache_bytes: 192 * 1024 * 1024,
        });
        let mut state = Self {
            app_data,
            engine: None,
            current_project_path: None,
            player,
            recent_files: Vec::new(),
        };
        state.load_recent_files();
        Ok(state)
    }

    pub fn new_project(&mut self, name: impl Into<String>) {
        let project = EditorProject::new(name);
        self.engine = Some(EngineStore::new(project));
        self.current_project_path = None;
        self.push_preview(false);
    }

    pub fn open_project(&mut self, path: &Path) -> Result<(), AppError> {
        let oct = OctProj::load_from_file(path)?.migrate()?;
        let project = oct.project;
        self.engine = Some(EngineStore::new(project));
        self.current_project_path = Some(path.to_path_buf());
        self.push_preview(false);
        self.push_recent(path);
        Ok(())
    }

    /// Dispatch a command through the engine reducer and propagate the result
    /// to the native preview (seek-only for playhead moves, full reload for
    /// content edits). This keeps the UI a pure view over Rust state.
    pub fn dispatch(&mut self, cmd: EditorCommand) -> Result<UiHint, AppError> {
        let engine = self.engine.clone().ok_or(AppError::NoProject)?;
        engine.dispatch(cmd.clone())?;
        let hint = match preview_effect(&cmd) {
            PreviewEffect::Seek => {
                if let Some(proj) = self.project() {
                    self.player.seek_ms(proj.ui.playhead_ms);
                }
                UiHint::PlayheadChanged
            }
            PreviewEffect::ReloadKeep => {
                self.push_preview(true);
                UiHint::ContentChanged
            }
            PreviewEffect::None => {
                match &cmd {
                    EditorCommand::SetSelection { .. } => UiHint::SelectionChanged,
                    _ => UiHint::Nothing,
                }
            }
        };
        Ok(hint)
    }

    /// Send the current project's engine snapshot to the player.
    pub fn push_preview(&self, keep_position: bool) {
        if let Some(project) = self.project() {
            let snap = engine_snapshot(&project);
            self.player.load(snap, keep_position);
        }
    }

    pub fn save_project(&mut self) -> Result<(), AppError> {
        let path = self.current_project_path.clone().ok_or(AppError::NoProject)?;
        self.save_project_to(&path)
    }

    pub fn save_project_to(&mut self, path: &Path) -> Result<(), AppError> {
        let engine = self.engine.as_ref().ok_or(AppError::NoProject)?;
        let project = engine.get();
        let oct = OctProj::new(project);
        oct.save_to_file(path)?;
        self.current_project_path = Some(path.to_path_buf());
        self.push_recent(path);
        Ok(())
    }

    pub fn save_project_as(&mut self, path: &Path) -> Result<(), AppError> {
        self.save_project_to(path)
    }

    pub fn has_project(&self) -> bool {
        self.engine.is_some()
    }

    pub fn project(&self) -> Option<EditorProject> {
        self.engine.as_ref().map(|e| e.get())
    }

    fn push_recent(&mut self, path: &Path) {
        self.recent_files.retain(|p| p != path);
        self.recent_files.insert(0, path.to_path_buf());
        self.recent_files.truncate(10);
        self.persist_recent_files();
    }

    fn recent_file_path(&self) -> PathBuf {
        self.app_data.paths.settings.join("recent.json")
    }

    fn load_recent_files(&mut self) {
        let p = self.recent_file_path();
        if let Ok(data) = std::fs::read_to_string(&p) {
            if let Ok(files) = serde_json::from_str::<Vec<String>>(&data) {
                self.recent_files = files.into_iter().map(PathBuf::from).collect();
            }
        }
    }

    fn persist_recent_files(&self) {
        let p = self.recent_file_path();
        let files: Vec<String> = self.recent_files.iter().map(|p| p.display().to_string()).collect();
        let _ = std::fs::write(&p, serde_json::to_string_pretty(&files).unwrap_or_default());
    }

    pub fn autosave(&self) -> Result<(), AppError> {
        let engine = self.engine.as_ref().ok_or(AppError::NoProject)?;
        let project = engine.get();
        let oct = OctProj::new(project);
        std::fs::create_dir_all(self.app_data.paths.projects.clone())?;
        oct.save_to_file(&self.app_data.paths.projects.join("autosave.octproj"))?;
        Ok(())
    }

    pub fn recover_autosave(&mut self) -> Result<bool, AppError> {
        let p = self.app_data.paths.projects.join("autosave.octproj");
        if p.exists() {
            self.open_project(&p)?;
            // Keep a pointer to the autosave so re-save without an explicit
            // path still writes the real project. The recovery banner in the
            // UI decides whether to re-point.
            Ok(true)
        } else {
            Ok(false)
        }
    }
}
