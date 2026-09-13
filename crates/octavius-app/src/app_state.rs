//! Top-level application state — owns project + media + playback + export.

use octavius_core::model::EditorProject;
use octavius_core::EngineStore;
use octavius_media::registry::AssetRegistry;
use octavius_playback::clock::PlaybackClock;
use octavius_project::app_data::{AppData, AppDataPaths};
use octavius_project::octproj::{OctProj, OctProjError};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;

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
}

pub struct AppState {
    pub app_data: AppData,
    pub engine: Option<Arc<EngineStore>>,
    pub current_project_path: Option<PathBuf>,
    pub playback: PlaybackClock,
    pub recent_files: Vec<PathBuf>,
}

impl AppState {
    pub fn new() -> Result<Self, AppError> {
        let app_data = AppData::init().map_err(|e| AppError::Media(e.to_string()))?;
        let mut state = Self {
            app_data,
            engine: None,
            current_project_path: None,
            playback: PlaybackClock::new(),
            recent_files: Vec::new(),
        };
        state.load_recent_files();
        Ok(state)
    }

    pub fn new_project(&mut self, name: impl Into<String>) {
        let project = EditorProject::new(name);
        self.engine = Some(EngineStore::new(project));
        self.current_project_path = None;
        self.playback = PlaybackClock::new();
    }

    pub fn open_project(&mut self, path: &Path) -> Result<(), AppError> {
        let oct = OctProj::load_from_file(path)?;
        let oct = oct.migrate()?;
        let project = oct.project;
        self.engine = Some(EngineStore::new(project));
        self.current_project_path = Some(path.to_path_buf());
        self.push_recent(path);
        Ok(())
    }

    pub fn save_project(&mut self) -> Result<(), AppError> {
        let path = self.current_project_path.clone()
            .ok_or(AppError::NoProject)?;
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

    pub fn has_project(&self) -> bool { self.engine.is_some() }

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
        let autosave_path = self.app_data.paths.projects.join("autosave.octproj");
        std::fs::create_dir_all(self.app_data.paths.projects.clone())?;
        oct.save_to_file(&autosave_path)?;
        Ok(())
    }

    pub fn recover_autosave(&mut self) -> Result<bool, AppError> {
        let p = self.app_data.paths.projects.join("autosave.octproj");
        if p.exists() {
            self.open_project(&p)?;
            // Clear the autosave path so next save goes to proper location
            self.current_project_path = None;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}
