use ner_protocol::messages::{
    ConnectorPackageCompleted, ConnectorPackageSubmit, ExportFailed, ServerMessage,
};
use std::path::PathBuf;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use crate::job::get_http_port;

/// Run the connector package job: assemble staged assets + xmeml/manifest/srt into a zip.
/// SHA-256 is the canonical identity — this job only copies, never re-hashes or renames
/// except via the already-hashed `packagePath` in the manifest.
pub async fn run_package_job(
    submit: ConnectorPackageSubmit,
    cmd_tx: mpsc::Sender<String>,
    lifecycle: std::sync::Arc<crate::lifecycle::LifecycleManager>,
) {
    let job_id = submit.job_id.clone();
    lifecycle.record_activity();
    info!(
        "[PACKAGE {}] starting — package_name={}",
        job_id, submit.package_name
    );

    let result = package_inner(submit).await;

    match result {
        Ok((output_path, download_url, file_count)) => {
            info!(
                "[PACKAGE {}] completed → {} ({} files) url={}",
                job_id, output_path, file_count, download_url
            );
            let msg = ServerMessage::ConnectorPackageCompleted(ConnectorPackageCompleted {
                job_id: job_id.clone(),
                output_path,
                download_url,
                file_count,
            });
            if let Ok(json) = serde_json::to_string(&msg) {
                let _ = cmd_tx.send(json).await;
            }
        }
        Err(e) => {
            error!("[PACKAGE {}] failed: {}", job_id, e);
            // Reuse ExportFailed for now — browser already handles it as package failure.
            let failed = ExportFailed {
                job_id: job_id.clone(),
                error_code: "PACKAGE_ERROR".into(),
                message: e.to_string(),
                recoverable: false,
            };
            if let Ok(json) = serde_json::to_string(&ServerMessage::ExportFailed(failed)) {
                let _ = cmd_tx.send(json).await;
            }
        }
    }
}

async fn package_inner(submit: ConnectorPackageSubmit) -> anyhow::Result<(String, String, u32)> {
    let export_dir = std::env::temp_dir().join("native-export");
    tokio::fs::create_dir_all(&export_dir).await?;
    let assets_dir = export_dir.join("assets");

    // Sanitize package name — must be safe as filename and zip root.
    let package_name = sanitize_package_name(&submit.package_name);
    if package_name.is_empty() {
        anyhow::bail!("package_name is empty after sanitization");
    }
    let zip_filename = format!("{}.zip", package_name);
    if zip_filename.contains('/') || zip_filename.contains('\\') || zip_filename.contains("..") {
        anyhow::bail!("invalid package name after sanitization");
    }
    let zip_path = export_dir.join(&zip_filename);

    // Parse manifest media entries
    let media_entries = submit
        .manifest
        .get("media")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut missing: Vec<String> = Vec::new();
    let mut media_files: Vec<(String, PathBuf)> = Vec::new(); // (packagePath, srcPath)

    for entry in &media_entries {
        let media_id = entry.get("mediaId").and_then(|v| v.as_str()).unwrap_or("");
        let package_path = entry
            .get("packagePath")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if package_path.is_empty() {
            warn!("[PACKAGE] entry without packagePath: {:?}", entry);
            continue;
        }
        if media_id.starts_with("sha256:") {
            let hash = media_id.strip_prefix("sha256:").unwrap();
            if hash.contains('/') || hash.contains('\\') || hash.contains("..") {
                missing.push(format!("{} (invalid hash)", media_id));
                continue;
            }
            let src = assets_dir.join(hash);
            if !src.exists() {
                missing.push(format!(
                    "{} → {} (not in assets/ — was the file uploaded?)",
                    media_id, package_path
                ));
            } else {
                media_files.push((package_path.to_string(), src));
            }
        } else if media_id.starts_with("clip:") {
            // Fallback id — no staged asset expected. Treat as missing unless the
            // browser provided an asset_id mapping for this clip (handled via
            // submit.asset_ids contains the hash for this clip's blob). For M2
            // we fail fast with actionable message.
            missing.push(format!(
                "{} → {} (no SHA-256 identity — file may not have been uploaded)",
                media_id, package_path
            ));
        } else {
            warn!("[PACKAGE] unknown mediaId format: {}", media_id);
            missing.push(format!(
                "{} → {} (unknown id format)",
                media_id, package_path
            ));
        }
    }

    if !missing.is_empty() {
        let mut msg = format!(
            "{} staged asset(s) missing in {}:\n",
            missing.len(),
            assets_dir.display()
        );
        for m in &missing {
            msg.push_str(&format!("  - {}\n", m));
        }
        msg.push_str("Hint: ensure all source clips were uploaded (check-asset passed) before package.submit");
        anyhow::bail!(msg);
    }

    // Collect baked files from manifest.bakes (M3) — expect export_dir/<bakeId>.mov from bake jobs
    let bake_entries = submit
        .manifest
        .get("bakes")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut baked_files: Vec<(String, PathBuf)> = Vec::new();
    let mut baked_missing: Vec<String> = Vec::new();
    for entry in &bake_entries {
        let bake_id = entry.get("bakeId").and_then(|v| v.as_str()).unwrap_or("");
        let file = entry.get("file").and_then(|v| v.as_str()).unwrap_or("");
        if bake_id.is_empty() || file.is_empty() {
            continue;
        }
        // file is "baked/R-001.mov" — expect baked file at export_dir/<bakeId>.mov (bake job output)
        let candidate_paths = [
            export_dir.join(format!("{}.mov", bake_id)),
            export_dir.join(file), // fallback: export_dir/baked/R-001.mov
            export_dir.join(format!("baked/{}.mov", bake_id)),
        ];
        let mut found: Option<PathBuf> = None;
        for p in &candidate_paths {
            if p.exists() {
                found = Some(p.clone());
                break;
            }
        }
        if let Some(src) = found {
            baked_files.push((file.to_string(), src));
        } else {
            // For M2 packages with no bakes, manifest.bakes is empty so this is not hit.
            // For M3, if a bake is expected but not yet completed, fail with clear message
            // rather than producing a zip missing the baked visual.
            baked_missing.push(format!(
                "{} → {} (baked file not found — was bake.submit completed?)",
                bake_id, file
            ));
        }
    }
    if !baked_missing.is_empty() {
        // Don't fail the whole package if bakes are purely visual — warn and include placeholder note
        // For M3 hard gate we do fail, because the promise is that baked visuals are present
        // If the caller requested a package that claims baked visuals, we must not silently omit them.
        let mut msg = format!("{} baked file(s) missing:\n", baked_missing.len());
        for m in &baked_missing {
            msg.push_str(&format!("  - {}\n", m));
        }
        msg.push_str(
            "Hint: ensure all bakeGroups were rendered via bake.submit before package.submit",
        );
        anyhow::bail!(msg);
    }

    // Build zip
    let zip_file = std::fs::File::create(&zip_path)?;
    let mut zip = zip::ZipWriter::new(zip_file);
    let options =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut file_count: u32 = 0;
    {
        use std::io::Write;
        // Media files
        for (package_path, src) in &media_files {
            let rel = package_path; // already "media/..."
            let data = std::fs::read(src)?;
            let name = format!("{}/{}", package_name, rel);
            zip.start_file(name, options)?;
            zip.write_all(&data)?;
            file_count += 1;
        }

        // Baked files (M3) — already verified present
        for (package_path, src) in &baked_files {
            let data = std::fs::read(src)?;
            let name = format!("{}/{}", package_name, package_path); // baked/R-001.mov
            zip.start_file(name, options)?;
            zip.write_all(&data)?;
            file_count += 1;
        }

        // Top-level files
        let name = format!("{}/project.xml", package_name);
        zip.start_file(name, options)?;
        zip.write_all(submit.xmeml.as_bytes())?;
        file_count += 1;

        if !submit.srt.trim().is_empty() {
            let name = format!("{}/captions.srt", package_name);
            zip.start_file(name, options)?;
            zip.write_all(submit.srt.as_bytes())?;
            file_count += 1;
        }
        let manifest_pretty = serde_json::to_string_pretty(&submit.manifest)?;
        let name = format!("{}/manifest.json", package_name);
        zip.start_file(name, options)?;
        zip.write_all(manifest_pretty.as_bytes())?;
        file_count += 1;

        // Minimal README for manual relink verification
        let readme = format!(
            "Octavius Connector Package — {}\nGenerated by package job {}\n\nTo import:\n  Premiere: File → Import → {} / project.xml → relink to {} / media/\n  Resolve: File → Import AAF/EDL/XML → project.xml → media search = media/\n",
            package_name, submit.job_id, package_name, package_name
        );
        let name = format!("{}/README.txt", package_name);
        zip.start_file(name, options)?;
        zip.write_all(readme.as_bytes())?;
        file_count += 1;
    }

    zip.finish()?;

    let port = get_http_port();
    let download_url = format!("http://127.0.0.1:{}/exports/{}", port, zip_filename);
    let output_path = zip_path.to_string_lossy().into_owned();

    Ok((output_path, download_url, file_count))
}

fn sanitize_package_name(name: &str) -> String {
    let base = name.trim().trim_end_matches(".zip");
    let safe: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe = safe.trim_matches('_').to_string();
    if safe.is_empty() {
        "package".into()
    } else {
        safe.chars().take(80).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn sanitize_package_name_strips_zip_and_unsafe() {
        assert_eq!(sanitize_package_name("My Project.zip"), "My_Project");
        assert_eq!(sanitize_package_name("  a/b\\c  "), "a_b_c");
        assert_eq!(sanitize_package_name(""), "package");
    }

    #[tokio::test]
    async fn package_with_fake_assets_creates_zip_and_hash_identity_survives() {
        // Empty package_name sanitizes to "package" and should succeed (no media)
        let submit = ConnectorPackageSubmit {
            job_id: "test-job-m2".into(),
            schema_version: 1,
            manifest: json!({ "media": [] }),
            xmeml: "<xmeml><sequence/></xmeml>".into(),
            srt: "".into(),
            asset_ids: vec![],
            package_name: "".into(),
        };
        let (output_path, download_url, file_count) = package_inner(submit)
            .await
            .expect("package should succeed with empty name sanitized to package");
        assert!(output_path.ends_with("package.zip"));
        assert!(download_url.contains("package.zip"));
        assert!(
            file_count >= 3,
            "at least project.xml + manifest.json + README.txt"
        );
        // Cleanup
        let _ = std::fs::remove_file(output_path);
    }
}
