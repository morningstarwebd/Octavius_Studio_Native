//! Durable application-data layout — replaces `%TEMP%\native-export` wipes.
//! All persistent state lives under `%LOCALAPPDATA%\OctaviusStudio` (Windows)
//! or the platform equivalent via `dirs::config_dir` / `data_dir`.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AppDataPaths {
    pub root: PathBuf,
    pub projects: PathBuf,
    pub assets: PathBuf,
    pub proxies: PathBuf,
    pub thumbnails: PathBuf,
    pub waveforms: PathBuf,
    pub render_cache: PathBuf,
    pub fonts: PathBuf,
    pub logs: PathBuf,
    pub settings: PathBuf,
    pub updates: PathBuf,
}

impl AppDataPaths {
    /// Resolve the platform-correct root directory.
    pub fn resolve() -> Self {
        let root = dirs::data_local_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("OctaviusStudio");

        Self {
            projects: root.join("projects"),
            assets: root.join("assets"),
            proxies: root.join("cache").join("proxies"),
            thumbnails: root.join("cache").join("thumbnails"),
            waveforms: root.join("cache").join("waveforms"),
            render_cache: root.join("cache").join("render"),
            fonts: root.join("cache").join("fonts"),
            logs: root.join("logs"),
            settings: root.join("settings"),
            updates: root.join("updates"),
            root,
        }
    }

    /// Ensure all directories exist.
    pub fn ensure_all(&self) -> anyhow::Result<()> {
        for dir in [
            &self.root,
            &self.projects,
            &self.assets,
            &self.proxies,
            &self.thumbnails,
            &self.waveforms,
            &self.render_cache,
            &self.fonts,
            &self.logs,
            &self.settings,
            &self.updates,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

pub struct AppData {
    pub paths: AppDataPaths,
}

impl AppData {
    pub fn init() -> anyhow::Result<Self> {
        let paths = AppDataPaths::resolve();
        paths.ensure_all()?;
        Ok(Self { paths })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_resolve_nonempty() {
        let p = AppDataPaths::resolve();
        assert!(p.root.to_string_lossy().contains("OctaviusStudio"));
    }
}
