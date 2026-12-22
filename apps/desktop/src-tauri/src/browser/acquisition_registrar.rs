//! Asset registrar: hash-named storage, deduplication, and the
//! Octavius import boundary.
//!
//! Storage rule: validated bytes live at `assets_dir/<sha256>.<ext>` —
//! the exact layout the runtime resolver already understands
//! (`runtime://sha256:<hash>` → `assets_dir/<hash>` + extension
//! fallbacks). Acquisition writes into the existing convention; nothing
//! new to resolve, nothing new to teach the player.
//!
//! Deduplication happens BEFORE Octavius creates another logical asset:
//! the registrar scans the store's media rows for the digest, and on a
//! match the run ends as a reuse — same bytes, same asset, even if the
//! source URL changed.

use std::path::{Path, PathBuf};

use super::acquisition_validate::MediaFacts;
use super::research_acquisition::{
    AcquisitionProvenance, MediaKind, ValidatedAsset,
};

/// The store-relative import handoff: everything the existing
/// `commit_staged_import` tail needs, assembled in one place.
#[derive(Debug, Clone)]
pub struct AssetImportRequest {
    /// The hash-named file to import.
    pub stored_path: PathBuf,
    pub provenance: octavius_core::model::AssetProvenance,
    pub asset_id: String,
    pub sha256: String,
}

/// Extension by confirmed container — the decoder's word, never the URL's.
pub fn extension_for_container(container: &str) -> &'static str {
    let lower = container.to_ascii_lowercase();
    if lower.contains("mp4") || lower == "mov" {
        "mp4"
    } else if lower.contains("webm") || lower.contains("matroska") {
        "webm"
    } else if lower.contains("png") {
        "png"
    } else if lower.contains("jpeg") || lower.contains("jpg") {
        "jpg"
    } else if lower.contains("gif") {
        "gif"
    } else if lower.contains("webp") {
        "webp"
    } else {
        "bin"
    }
}

/// The hash-named home of these bytes. Deterministic: the same
/// digest always names the same path, on every machine, every run.
pub fn stored_path_for(assets_dir: &Path, sha256: &str, extension: &str) -> PathBuf {
    assets_dir.join(format!("{sha256}.{extension}"))
}

/// Scan the store's media rows for this digest. Returns the existing
/// asset id on a match — the run reuses it instead of importing again.
/// Only assets whose recorded provenance carries the same sha256 match:
/// filename, URL, and title similarity are not identity.
pub fn find_existing_asset(
    rows: &[octavius_core::model::MediaAsset],
    sha256: &str,
) -> Option<String> {
    rows.iter().find_map(|asset| {
        let digest = asset.provenance.as_ref().map(|p| p.sha256.as_str())?;
        (digest == sha256).then(|| asset.id.clone())
    })
}

/// Move staged bytes into the content store and write the provenance
/// sidecar beside them (`<sha256>.provenance.json`). The sidecar is the
/// audit copy: the store's MediaAsset carries the import-time provenance,
/// the sidecar carries the acquisition-time truth, and the two agree
/// because both are built from the same struct.
pub fn store_validated_file(
    staged: &Path,
    assets_dir: &Path,
    sha256: &str,
    extension: &str,
    provenance: &AcquisitionProvenance,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(assets_dir)
        .map_err(|error| format!("cannot create asset store: {error}"))?;
    let stored = stored_path_for(assets_dir, sha256, extension);
    if !stored.is_file() {
        std::fs::copy(staged, &stored)
            .map_err(|error| format!("cannot store asset bytes: {error}"))?;
    }
    let sidecar = assets_dir.join(format!("{sha256}.provenance.json"));
    if !sidecar.is_file() {
        let json = serde_json::to_string_pretty(provenance)
            .map_err(|error| format!("cannot serialize provenance: {error}"))?;
        std::fs::write(&sidecar, json)
            .map_err(|error| format!("cannot write provenance sidecar: {error}"))?;
    }
    Ok(stored)
}

/// Map acquisition provenance into the Octavius asset record. Field
/// discipline, enforced here:
///
/// - `sha256` travels verbatim — it is the dedup key downstream too.
/// - `license_name` carries the page's OBSERVED statement verbatim, or
///   nothing. It is never derived, defaulted, or converted into a
///   permission: `None` means "the page said nothing", exactly as it did
///   in research.
/// - `source_url` is the final URL the bytes arrived from; `original_url`
///   is the acquisition URL that was requested.
pub fn import_provenance(provenance: &AcquisitionProvenance) -> octavius_core::model::AssetProvenance {
    octavius_core::model::AssetProvenance {
        source_url: Some(provenance.final_url.clone()),
        source_domain: Some(provenance.source_domain.clone()),
        original_url: Some(provenance.acquisition_url.clone()),
        creator: None,
        license_name: provenance.observed_license.clone(),
        license_url: None,
        attribution_required: None,
        commercial_use: None,
        retrieved_at_ms: chrono_ms_now(provenance),
        sha256: provenance.sha256.clone(),
    }
}

fn chrono_ms_now(provenance: &AcquisitionProvenance) -> i64 {
    // The acquisition timestamp is ISO-8601 text; the asset record wants
    // epoch millis. Parse leniently, fall back to now — provenance text
    // stays authoritative in the sidecar either way.
    parse_iso8601_ms(&provenance.acquired_at).unwrap_or_else(now_ms)
}

fn parse_iso8601_ms(text: &str) -> Option<i64> {
    // Minimal RFC 3339 UTC parser ("2026-10-04T12:34:56Z", optional
    // fractional seconds). No date crate needed for one field.
    let text = text.trim().strip_suffix('Z')?;
    let (date, time) = text.split_once('T')?;
    let mut d = date.split('-');
    let (year, month, day): (i64, i64, i64) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    let (time, frac) = match time.split_once('.') {
        Some((t, f)) => (t, f),
        None => (time, "0"),
    };
    let mut t = time.split(':');
    let (hour, min, sec): (i64, i64, i64) = (
        t.next()?.parse().ok()?,
        t.next()?.parse().ok()?,
        t.next()?.parse().ok()?,
    );
    let frac_ms: i64 = format!("{frac:0<3}").chars().take(3).collect::<String>().parse().ok()?;
    let days = days_since_epoch(year, month, day)?;
    Some(days * 86_400_000 + hour * 3_600_000 + min * 60_000 + sec * 1000 + frac_ms)
}

fn days_since_epoch(year: i64, month: i64, day: i64) -> Option<i64> {
    if month < 1 || month > 12 || day < 1 || day > 31 {
        return None;
    }
    // Howard Hinnant's days-from-civil.
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Assemble the validated asset: deterministic id, confirmed media facts,
/// full provenance. Called once per run, after validation and hashing.
pub fn assemble_asset(
    request_sha_context: &AssetAssembly,
    facts: &MediaFacts,
    provenance: AcquisitionProvenance,
) -> ValidatedAsset {
    ValidatedAsset {
        asset_id: ValidatedAsset::asset_id_for_digest(&provenance.sha256),
        sha256: provenance.sha256.clone(),
        local_path: request_sha_context.stored_path.to_string_lossy().into_owned(),
        media_kind: request_sha_context.media_kind.clone(),
        container: Some(facts.container.clone()),
        codec: facts.codec.clone(),
        duration_ms: facts.duration_ms,
        width: facts.width,
        height: facts.height,
        provenance,
    }
}

/// The small context assembly needs beyond facts + provenance.
#[derive(Debug, Clone)]
pub struct AssetAssembly {
    pub stored_path: PathBuf,
    pub media_kind: MediaKind,
}

#[cfg(test)]
mod acquisition_registrar_tests {
    use super::super::research_acquisition::{AcquisitionMethod, AcquisitionProvenance};
    use super::*;

    fn provenance(sha: &str) -> AcquisitionProvenance {
        AcquisitionProvenance {
            research_task_id: "task-1".to_string(),
            candidate_rank: 1,
            candidate_score: 51,
            source_domain: "pixabay.com".to_string(),
            source_url: "https://pixabay.com/videos/city-1/".to_string(),
            canonical_url: "https://pixabay.com/videos/city-1/".to_string(),
            acquisition_url: "https://cdn.pixabay.com/video/1.mp4".to_string(),
            final_url: "https://cdn.pixabay.com/video/1.mp4?tok=x".to_string(),
            source_title: Some("City".to_string()),
            acquired_at: "2026-10-04T12:00:00Z".to_string(),
            acquisition_method: AcquisitionMethod::DirectDownload,
            provider: "direct_http".to_string(),
            http_status: 200,
            content_type: "video/mp4".to_string(),
            byte_length: 100,
            sha256: sha.to_string(),
            observed_license: None,
            validation_evidence: Vec::new(),
        }
    }

    #[test]
    fn the_store_path_is_deterministic_per_digest() {
        let dir = Path::new("/assets");
        let a = stored_path_for(dir, "abc123", "mp4");
        let b = stored_path_for(dir, "abc123", "mp4");
        let c = stored_path_for(dir, "def456", "mp4");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.file_name().unwrap(), "abc123.mp4");
    }

    #[test]
    fn dedup_matches_digest_only() {
        use octavius_core::model::{AssetProvenance as CoreProvenance, MediaAsset};
        let row = |id: &str, sha: Option<&str>| MediaAsset {
            id: id.to_string(),
            name: "x".to_string(),
            kind: "video".to_string(),
            duration: None,
            width: None,
            height: None,
            fps: None,
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path: None,
            source_url: None,
            provenance: sha.map(|s| CoreProvenance {
                source_url: None,
                source_domain: None,
                original_url: None,
                creator: None,
                license_name: None,
                license_url: None,
                attribution_required: None,
                commercial_use: None,
                retrieved_at_ms: 0,
                sha256: s.to_string(),
            }),
            storage_mode: None,
            content_hash: None,
            size_bytes: None,
            source_review: None,
            proxy: None,
        };
        let rows = vec![
            row("asset-old", Some("aaa")),
            row("asset-noprov", None),
        ];
        assert_eq!(find_existing_asset(&rows, "aaa"), Some("asset-old".to_string()));
        assert_eq!(find_existing_asset(&rows, "bbb"), None);
    }

    #[test]
    fn license_observation_passes_through_verbatim_never_derived() {
        // None stays None ("the page said nothing"); a statement stays a
        // statement. No boolean, no default, no legal conclusion.
        let bare = import_provenance(&provenance("aaa"));
        assert_eq!(bare.license_name, None);
        assert_eq!(bare.sha256, "aaa");

        let mut stated = provenance("bbb");
        stated.observed_license = Some("Free for commercial use".to_string());
        let mapped = import_provenance(&stated);
        assert_eq!(
            mapped.license_name,
            Some("Free for commercial use".to_string())
        );
        // URL roles are preserved, not collapsed.
        assert_eq!(
            mapped.source_url,
            Some("https://cdn.pixabay.com/video/1.mp4?tok=x".to_string())
        );
        assert_eq!(
            mapped.original_url,
            Some("https://cdn.pixabay.com/video/1.mp4".to_string())
        );
    }

    #[test]
    fn store_write_is_idempotent_per_digest() {
        let dir = std::env::temp_dir().join("octavius-acq-test-store");
        let _ = std::fs::create_dir_all(&dir);
        let staged = dir.join("staged.mp4");
        std::fs::write(&staged, b"bytes-v1").unwrap();
        let prov = provenance("aaa");
        let first = store_validated_file(&staged, &dir, "aaa", "mp4", &prov).unwrap();
        std::fs::write(&staged, b"bytes-v2-DIFFERENT").unwrap();
        let second = store_validated_file(&staged, &dir, "aaa", "mp4", &prov).unwrap();
        assert_eq!(first, second);
        // First write wins: same digest, same bytes, always.
        assert_eq!(std::fs::read(&first).unwrap(), b"bytes-v1");
        assert!(dir.join("aaa.provenance.json").is_file());
        let _ = std::fs::remove_file(&staged);
        let _ = std::fs::remove_file(&first);
        let _ = std::fs::remove_file(dir.join("aaa.provenance.json"));
    }
}
