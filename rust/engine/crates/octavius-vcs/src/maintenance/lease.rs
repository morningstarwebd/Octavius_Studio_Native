//! Object lease management for previews and background exports (§10.1, §10.8).

use crate::repository::Repository;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectLease {
    pub lease_id: String,
    pub commit_id: Option<String>,
    pub snapshot_id: Option<String>,
    pub purpose: String,
    pub created_at: i64,
    pub expires_at: i64,
}

pub fn acquire_lease(
    repo: &Repository,
    commit_id: Option<&str>,
    snapshot_id: Option<&str>,
    purpose: &str,
    ttl_seconds: u64,
) -> io::Result<String> {
    let lease_dir = repo.root.join("leases");
    let _ = fs::create_dir_all(&lease_dir);

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let expires_ms = now_ms + (ttl_seconds as i64 * 1000);

    let lease_id = format!("lease_{}_{now_ms}", uuid::Uuid::new_v4().simple());
    let lease = ObjectLease {
        lease_id: lease_id.clone(),
        commit_id: commit_id.map(|s| s.to_string()),
        snapshot_id: snapshot_id.map(|s| s.to_string()),
        purpose: purpose.to_string(),
        created_at: now_ms,
        expires_at: expires_ms,
    };

    let file_path = lease_dir.join(format!("{lease_id}.json"));
    let bytes = serde_json::to_vec_pretty(&lease)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    octavius_format::atomic_write(&file_path, &bytes)?;

    Ok(lease_id)
}

pub fn release_lease(repo: &Repository, lease_id: &str) -> io::Result<()> {
    let file_path = repo.root.join("leases").join(format!("{lease_id}.json"));
    if file_path.exists() {
        let _ = fs::remove_file(file_path);
    }
    Ok(())
}
