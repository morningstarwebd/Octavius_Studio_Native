use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::Path;

use crate::config::BootstrapConfig;

/// Maximum bootstrap archive size (512 MiB, D-36).
pub const MAX_BOOTSTRAP_ARCHIVE_BYTES: usize = 512 * 1024 * 1024;

/// Verify archive size and SHA-256 integrity before extraction (D-36).
pub fn verify_archive_bytes(bytes: &[u8], expected_sha256_hex: &str) -> Result<()> {
    if bytes.is_empty() || bytes.len() > MAX_BOOTSTRAP_ARCHIVE_BYTES {
        bail!(
            "bootstrap archive size {} bytes is outside (0, {}]",
            bytes.len(),
            MAX_BOOTSTRAP_ARCHIVE_BYTES
        );
    }
    let expected = expected_sha256_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("invalid expected SHA-256 digest");
    }
    let actual = hex::encode(Sha256::digest(bytes));
    if actual != expected {
        bail!("bootstrap archive SHA-256 mismatch: expected {expected}, got {actual}");
    }
    Ok(())
}

pub fn run() -> Result<()> {
    let config = BootstrapConfig::detect();

    println!("Installing Trimora Native Runtime...");

    // Create install directory
    fs::create_dir_all(&config.install_dir)
        .context("Failed to create install directory")?;

    // Download runtime
    println!("Downloading runtime...");
    let url = config.release_url();
    let bytes = reqwest::blocking::get(&url)
        .context("Failed to download runtime")?
        .bytes()
        .context("Failed to read response")?;

    let expected_sha = std::env::var("OCTAVIUS_BOOTSTRAP_SHA256")
        .context("OCTAVIUS_BOOTSTRAP_SHA256 must be set to verify runtime archive integrity")?;
    verify_archive_bytes(&bytes, &expected_sha)?;

    // Extract ZIP safely (enclosed_name prevents Zip Slip)
    println!("Extracting...");
    let cursor = std::io::Cursor::new(bytes);
    let mut archive =
        zip::ZipArchive::new(cursor).context("Failed to open ZIP archive")?;

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .context("Failed to read ZIP entry")?;
        let Some(rel_path) = file.enclosed_name() else {
            bail!("unsafe ZIP entry path rejected");
        };
        let outpath = config.install_dir.join(rel_path);

        if file.is_dir() {
            fs::create_dir_all(&outpath).ok();
        } else {
            if let Some(parent) = outpath.parent() {
                fs::create_dir_all(parent).ok();
            }
            let mut outfile =
                fs::File::create(&outpath).context("Failed to create output file")?;
            std::io::copy(&mut file, &mut outfile)
                .context("Failed to extract file")?;
        }
    }

    // Make binary executable on Unix
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o755);
        fs::set_permissions(&config.runtime_binary, perms)?;
    }

    println!(
        "Installation complete: {}",
        config.runtime_binary.display()
    );
    println!("Run 'trimora-bootstrap start' to start the runtime.");

    Ok(())
}
