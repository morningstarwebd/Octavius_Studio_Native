//! Repository object storage methods conforming to §10.1 and §10.3.

use crate::objects::{CommitObject, CommitSummary, SnapshotObject};
use crate::repository::reader;
use super::Repository;
use octavius_format::atomic_write;
use std::io;
use std::path::PathBuf;

impl Repository {
    pub fn snapshot_path(&self, hash: &str) -> PathBuf {
        let (prefix, rest) = hash.split_at(2.min(hash.len()));
        self.root.join(format!("objects/snapshots/{prefix}/{rest}.snap"))
    }

    pub fn commit_path(&self, hash: &str) -> PathBuf {
        let (prefix, rest) = hash.split_at(2.min(hash.len()));
        self.root.join(format!("objects/commits/{prefix}/{rest}.json"))
    }

    pub fn summary_path(&self, hash: &str) -> PathBuf {
        let (prefix, rest) = hash.split_at(2.min(hash.len()));
        self.root.join(format!("metadata/summaries/{prefix}/{rest}.json"))
    }

    pub fn write_snapshot(&self, snapshot: &SnapshotObject) -> io::Result<()> {
        let path = self.snapshot_path(&snapshot.content_sha256);
        if path.exists() {
            return Ok(());
        }
        let bytes = serde_json::to_vec(snapshot)?;
        atomic_write(&path, &bytes)
    }

    pub fn read_snapshot(&self, hash: &str) -> io::Result<SnapshotObject> {
        reader::read_snapshot_object(&self.root, hash).map_err(Into::into)
    }

    pub fn write_commit(&self, commit: &CommitObject) -> io::Result<()> {
        let path = self.commit_path(&commit.id);
        if path.exists() {
            return Ok(());
        }
        let bytes = commit.canonical_payload_bytes()?;
        atomic_write(&path, &bytes)
    }

    pub fn read_commit(&self, hash: &str) -> io::Result<CommitObject> {
        reader::read_commit_object(&self.root, hash).map_err(Into::into)
    }

    pub fn write_summary(&self, summary: &CommitSummary) -> io::Result<()> {
        let path = self.summary_path(&summary.commit_id);
        if path.exists() {
            return Ok(());
        }
        let bytes = serde_json::to_vec_pretty(summary)?;
        atomic_write(&path, &bytes)
    }

    pub fn read_summary(&self, hash: &str) -> io::Result<CommitSummary> {
        reader::read_summary_object(&self.root, hash).map_err(Into::into)
    }
}
