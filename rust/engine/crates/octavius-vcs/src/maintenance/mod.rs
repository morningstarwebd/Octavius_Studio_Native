//! Repository maintenance: Leases, Integrity Verification, and Garbage Collection.
//!
//! Modular architecture conforming to §10.1, §10.8, and §20.2 physical line limit.

pub mod gc;
pub(crate) mod gc_roots;
pub mod integrity;
pub mod lease;

pub use gc::{garbage_collect, GcReport};
pub use integrity::{verify_integrity, IntegrityReport};
pub use lease::{acquire_lease, release_lease, ObjectLease};

use crate::repository::Repository;
use std::io;
use std::time::Duration;

pub struct VcsMaintenance;

impl VcsMaintenance {
    #[inline]
    pub fn acquire_lease(
        repo: &Repository,
        commit_id: Option<&str>,
        snapshot_id: Option<&str>,
        purpose: &str,
        ttl_seconds: u64,
    ) -> io::Result<String> {
        lease::acquire_lease(repo, commit_id, snapshot_id, purpose, ttl_seconds)
    }

    #[inline]
    pub fn release_lease(repo: &Repository, lease_id: &str) -> io::Result<()> {
        lease::release_lease(repo, lease_id)
    }

    #[inline]
    pub fn verify_integrity(repo: &Repository) -> io::Result<IntegrityReport> {
        integrity::verify_integrity(repo)
    }

    #[inline]
    pub fn garbage_collect(
        repo: &Repository,
        grace_period: Duration,
        dry_run: bool,
    ) -> io::Result<GcReport> {
        gc::garbage_collect(repo, grace_period, dry_run)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operations::VcsOperations;
    use octavius_core::fixtures::create_test_project;
    use tempfile::tempdir;

    #[test]
    fn repository_integrity_verification() {
        let dir = tempdir().unwrap();
        let repo = Repository::open_or_init(dir.path(), "integrity_proj").unwrap();
        let p = create_test_project("integ");

        let res = VcsOperations::save_version(&repo, &p, Some("v1".into()), None, None).unwrap();

        let report = VcsMaintenance::verify_integrity(&repo).unwrap();
        assert!(report.is_healthy);
        assert_eq!(report.total_commits, 1);
        assert_eq!(report.total_snapshots, 1);
        assert!(report.corrupt_commits.is_empty());
        assert!(report.corrupt_snapshots.is_empty());
        assert!(report.dangling_references.is_empty());

        let commit_file = repo
            .root
            .join("objects")
            .join("commits")
            .join(&res.commit_id[..2])
            .join(format!("{}.json", &res.commit_id[2..]));
        std::fs::write(&commit_file, b"corrupted bytes").unwrap();

        let corrupted_report = VcsMaintenance::verify_integrity(&repo).unwrap();
        assert!(!corrupted_report.is_healthy);
        assert_eq!(corrupted_report.corrupt_commits.len(), 1);
    }

    #[test]
    fn garbage_collection_with_active_leases_and_media_scanning() {
        let dir = tempdir().unwrap();
        let repo = Repository::open_or_init(dir.path(), "gc_proj").unwrap();
        let mut p = create_test_project("gc");
        p.clips.get_mut("clip-video-interview-1").unwrap().asset_id =
            Some("asset-uuid-critical".to_string());
        // The garbage collector scans clip→asset references; the gate now
        // requires the referenced asset to exist, so the critical asset is
        // registered here (previously the project relied on dangling refs).
        p.media_assets.push(octavius_core::model::MediaAsset {
            id: "asset-uuid-critical".to_string(),
            name: "CriticalSource.mp4".to_string(),
            kind: "video".to_string(),
            duration: Some(5000.0),
            width: Some(1920),
            height: Some(1080),
            fps: Some(30.0),
            probe: None,
            persist_status: Some("persisted".to_string()),
            asset_ref: Some("sha256-ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff".to_string()),
            decode_strategy: Some("browser".to_string()),
            native_path: Some("/media/footage/critical.mp4".to_string()),
            source_url: None,
            provenance: None,
            storage_mode: None,
            content_hash: None,
            size_bytes: None,
            source_review: None,
            proxy: None,
        });

        let res = VcsOperations::save_version(&repo, &p, Some("v1".into()), None, None).unwrap();

        let lease_id = VcsMaintenance::acquire_lease(
            &repo,
            Some(&res.commit_id),
            None,
            "Active export",
            3600,
        )
        .unwrap();

        let report = VcsMaintenance::garbage_collect(&repo, Duration::from_secs(0), false).unwrap();
        assert_eq!(report.reachable_commits, 1);
        assert_eq!(report.reachable_snapshots, 1);
        assert_eq!(report.pruned_commits, 0);
        assert_eq!(report.pruned_snapshots, 0);
        assert_eq!(report.active_leases_protected, 1);
        assert!(report
            .referenced_media_assets
            .contains("asset-uuid-critical"));

        VcsMaintenance::release_lease(&repo, &lease_id).unwrap();
    }
}
