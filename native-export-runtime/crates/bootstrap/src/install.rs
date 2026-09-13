use anyhow::{Context, Result};
use std::fs;
use std::io::Read;
use std::path::Path;

use crate::config::BootstrapConfig;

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

    // Extract ZIP
    println!("Extracting...");
    let cursor = std::io::Cursor::new(bytes);
    let mut archive =
        zip::ZipArchive::new(cursor).context("Failed to open ZIP archive")?;

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .context("Failed to read ZIP entry")?;
        let outpath = config.install_dir.join(file.mangled_name());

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
