//! Canonical model-directory resolver shared by every native caller.
//!
//! There is exactly one model root: `<app-data>/models`. Both caption
//! generation and clipping must resolve through this module; neither may
//! invent a second directory or silently substitute a model profile.
//! Discovery is verified against the pinned manifest SHA-256 — a file that
//! merely exists is NOT treated as installed.

use std::path::{Path, PathBuf};

use crate::error::{CaptionError, ErrorCode};
use crate::models::manager::{destination, list_installed, models_dir, ModelState};
use crate::models::manifest::{entry, roles, ModelRole};
use crate::types::Profile;

/// The single canonical root for installed models.
#[must_use]
pub fn canonical_models_dir(data_dir: &Path) -> PathBuf {
    models_dir(data_dir)
}

/// Path of a verified install for a profile/role. Pure path logic; no I/O.
#[must_use]
pub fn installed_model_path(data_dir: &Path, profile: Profile, role: ModelRole) -> PathBuf {
    destination(data_dir, &entry(profile, role))
}

/// True only when every role the profile actually uses is hash-verified.
#[must_use]
pub fn is_profile_installed(profile: Profile, data_dir: &Path) -> bool {
    let states = list_installed(profile, data_dir);
    let required = roles(profile);
    !required.is_empty()
        && required
            .iter()
            .all(|role| states.get(role.as_str()) == Some(&ModelState::Installed))
}

/// Resolve a profile. An explicit choice is honoured (and verified); when no
/// choice is supplied the first verified installed profile is returned.
/// Fail closed with `ModelNotInstalled` — never downgrade or guess.
pub fn resolve_profile(
    data_dir: &Path,
    requested: Option<Profile>,
) -> Result<Profile, CaptionError> {
    if let Some(profile) = requested {
        if is_profile_installed(profile, data_dir) {
            return Ok(profile);
        }
        return Err(CaptionError::new(
            ErrorCode::ModelNotInstalled,
            "models",
            format!(
                "requested profile {} is not verified-installed in {}",
                profile.as_str(),
                canonical_models_dir(data_dir).display()
            ),
        ));
    }
    // Preference order is deliberate and documented: Quality first, then Lite.
    for profile in [Profile::Quality, Profile::Lite] {
        if is_profile_installed(profile, data_dir) {
            return Ok(profile);
        }
    }
    Err(CaptionError::new(
        ErrorCode::ModelNotInstalled,
        "models",
        format!(
            "no verified model installed in {}",
            canonical_models_dir(data_dir).display()
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_dir() -> PathBuf {
        std::env::temp_dir().join(format!(
            "octavius-model-resolver-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ))
    }

    #[test]
    fn canonical_root_is_app_data_models() {
        let dir = Path::new("C:/appdata/octavius");
        assert_eq!(canonical_models_dir(dir), dir.join("models"));
        assert_eq!(canonical_models_dir(dir).parent(), Some(dir));
    }

    #[test]
    fn installed_path_matches_manifest_filename() {
        let dir = Path::new("C:/appdata/octavius");
        for profile in [Profile::Quality, Profile::Lite] {
            let expected = entry(profile, ModelRole::Transcription).filename;
            assert_eq!(
                installed_model_path(dir, profile, ModelRole::Transcription),
                canonical_models_dir(dir).join(expected)
            );
        }
    }

    #[test]
    fn empty_directory_fails_closed() {
        let dir = empty_dir();
        assert!(resolve_profile(&dir, None).is_err());
        assert!(!is_profile_installed(Profile::Lite, &dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_present_but_corrupt_file_is_not_installed() {
        let dir = empty_dir();
        let path = installed_model_path(&dir, Profile::Lite, ModelRole::Transcription);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"not a gguf model").unwrap();
        assert!(!is_profile_installed(Profile::Lite, &dir));
        assert!(resolve_profile(&dir, Some(Profile::Lite)).is_err());
        assert!(resolve_profile(&dir, None).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
