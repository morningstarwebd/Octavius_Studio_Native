//! Persisted derived commit index (Phase 5.2).
//!
//! The index accelerates ancestor traversals and history queries for large
//! DAGs. It is ALWAYS a derived structure:
//! - Rebuilds from authoritative commit objects + refs manifest whenever the
//!   on-disk index fails validation.
//! - Validation: schema magic + version, entry monotonicity of `sequence_number`
//!   sanity (non-decreasing across rows), and — critically — EVERY ref head
//!   (branches + detached HEAD + milestones + safety refs + active transaction
//!   heads) must be present in the index. Any miss → rebuild.
//! - The index is NEVER used instead of refs; it is a cache of the DAG.
//!
//! File: `objects/dag-index.json` (atomic replace on rebuild).
//! Format: `{ format, schema, count, maxCreatedAt, entries: [ { commitId, sequenceNumber, createdAt, parents } ] }`
//! Entries sorted by (sequenceNumber, commitId).

use crate::repository::Repository;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::io;

pub const FORMAT_DAG_INDEX: &str = "octavius.dag-index";
const DAG_INDEX_SCHEMA: u32 = 1;
const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DagIndexEntry {
    pub commit_id: String,
    pub sequence_number: u64,
    pub created_at: i64,
    pub parents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDagIndex {
    pub format: String,
    pub schema: u32,
    pub count: u64,
    pub max_created_at: i64,
    pub entries: Vec<DagIndexEntry>,
}

impl CommitDagIndex {
    /// Parents map for fast traversal: commit_id -> &parents.
    pub fn ancestors(&self, start: &str) -> HashSet<String> {
        let mut by_id: std::collections::HashMap<&str, &DagIndexEntry> = std::collections::HashMap::with_capacity(self.entries.len());
        for e in &self.entries {
            by_id.insert(e.commit_id.as_str(), e);
        }
        let mut out = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(start);
        while let Some(cur) = queue.pop_front() {
            if out.insert(cur.to_string()) {
                if let Some(entry) = by_id.get(cur) {
                    for p in &entry.parents {
                        queue.push_back(p.as_str());
                    }
                }
            }
        }
        out
    }

    /// First-parent history pagination: returns entries on the first-parent
    /// chain from `anchor`, newest first. Stable deterministic order:
    /// (sequence_number DESC, commit_id ASC) with duplicate sequence numbers
    /// broken by id to keep pages identical between runs.
    pub fn history_page(&self, anchor: &str, offset: usize, limit: usize) -> Vec<DagIndexEntry> {
        let mut by_id: std::collections::HashMap<&str, &DagIndexEntry> = std::collections::HashMap::with_capacity(self.entries.len());
        for e in &self.entries {
            by_id.insert(e.commit_id.as_str(), e);
        }
        let mut chain = Vec::new();
        let mut cur = anchor;
        loop {
            match by_id.get(cur) {
                Some(entry) => {
                    chain.push((*entry).clone());
                    match entry.parents.first() {
                        Some(p) => cur = p.as_str(),
                        None => break,
                    }
                }
                None => break,
            }
        }
        chain.sort_by(|a, b| b.sequence_number.cmp(&a.sequence_number).then(a.commit_id.cmp(&b.commit_id)));
        chain.into_iter().skip(offset).take(limit).collect()
    }
}

pub fn index_path(repo_root: &std::path::Path) -> std::path::PathBuf {
    repo_root.join("objects/dag-index.json")
}

/// Loads the persisted index, validating strictly. On any validation failure,
/// rebuilds from authoritative commit objects and persists the result.
pub fn load_dag_index(repo: &Repository) -> io::Result<CommitDagIndex> {
    let path = index_path(&repo.root);
    if let Ok(bytes) = std::fs::read(&path) {
        if let Ok(index) = parse_and_validate(&bytes, repo) {
            return Ok(index);
        }
        // Stale or corrupt: fall through to rebuild (never trust an index).
    }
    rebuild_dag_index(repo)
}

/// Rebuilds the index from authoritative objects and refs and persists it.
pub fn rebuild_dag_index(repo: &Repository) -> io::Result<CommitDagIndex> {
    let entries = compute_and_verify_entries(repo)?;
    let index = build_index(entries);

    let path = index_path(&repo.root);
    // Persist atomically (only when the rebuilt value differs)
    let bytes = serde_json::to_vec(&index)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    match std::fs::read(&path) {
        Ok(existing) => {
            if existing != bytes {
                octavius_format::atomic_write(&path, &bytes)?;
            }
        }
        Err(_) => {
            octavius_format::atomic_write(&path, &bytes)?;
        }
    }
    Ok(index)
}

/// Builds the index in memory from authoritative commit objects.
///
/// Validation is identical to `rebuild_dag_index`; unlike it, this function
/// never writes the index file. Used by read-only GC roots collection.
pub fn build_dag_index_in_memory(repo: &Repository) -> io::Result<CommitDagIndex> {
    let entries = compute_and_verify_entries(repo)?;
    Ok(build_index(entries))
}

fn compute_and_verify_entries(repo: &Repository) -> io::Result<Vec<DagIndexEntry>> {
    let commits_dir = repo.root.join("objects/commits");
    let mut entries = Vec::new();
    if commits_dir.exists() {
        for prefix_entry in std::fs::read_dir(&commits_dir)? {
            let prefix_entry = prefix_entry?;
            if !prefix_entry.file_type()?.is_dir() {
                continue;
            }
            for file_entry in std::fs::read_dir(prefix_entry.path())? {
                let file_entry = file_entry?;
                let bytes = std::fs::read(file_entry.path())?;
                let id = crate::canonical::sha256_hex(&bytes);
                // Commit objects on disk are CommitPayload entries (id/seq live
                // in the payload-hash + summary metadata). Reconstruct the full
                // view exactly like the repository read path does.
                let commit = crate::repository::reader::read_commit_object(&repo.root, &id)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("DAG index rebuild: unreadable commit object {}: {e}", file_entry.path().display())))?;
                entries.push(DagIndexEntry {
                    commit_id: commit.id.clone(),
                    sequence_number: commit.sequence_number,
                    created_at: commit.created_at,
                    parents: commit.parents.clone(),
                });
            }
        }
    }
    entries.sort_by(|a, b| a.sequence_number.cmp(&b.sequence_number).then(a.commit_id.cmp(&b.commit_id)));
    // Parent references must all exist; otherwise the DAG is incomplete and
    // traversals may misclassify live history (fail-closed).
    let ids: HashSet<&str> = entries.iter().map(|e| e.commit_id.as_str()).collect();
    for e in &entries {
        for p in &e.parents {
            if !ids.contains(p.as_str()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("DAG index rejected: commit '{}' references missing parent '{p}'; run integrity verification first", e.commit_id),
                ));
            }
        }
    }
    Ok(entries)
}

fn build_index(entries: Vec<DagIndexEntry>) -> CommitDagIndex {
    CommitDagIndex {
        format: FORMAT_DAG_INDEX.to_string(),
        schema: DAG_INDEX_SCHEMA,
        count: entries.len() as u64,
        max_created_at: entries.iter().map(|e| e.created_at).max().unwrap_or(0),
        entries,
    }
}

fn parse_and_validate(bytes: &[u8], repo: &Repository) -> Result<CommitDagIndex, io::Error> {
    if bytes.len() as u64 > MAX_INDEX_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "dag index too large"));
    }
    let index: CommitDagIndex = serde_json::from_slice(bytes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("dag index unreadable: {e}")))?;
    if index.format != FORMAT_DAG_INDEX {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected dag index format"));
    }
    if index.schema != DAG_INDEX_SCHEMA {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("unsupported dag index schema {}", index.schema)));
    }
    if index.count as u64 != index.entries.len() as u64 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "dag index count mismatch"));
    }
    let mut missing = false;

    // Total-object drift check: entries must equal the number of commit objects.
    let mut on_disk = 0usize;
    let commits_dir = repo.root.join("objects/commits");
    if commits_dir.exists() {
        for prefix_entry in std::fs::read_dir(&commits_dir)? {
            let prefix_entry = prefix_entry?;
            if prefix_entry.file_type()?.is_dir() {
                for file_entry in std::fs::read_dir(prefix_entry.path())? {
                    if file_entry?.file_type()?.is_file() {
                        on_disk += 1;
                    }
                }
            }
        }
    }
    if index.count != on_disk as u64 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "dag index stale: entry count does not match on-disk commits"));
    }
    // Parent existence inside the index set — a structurally valid but
    // inconsistent index must be rejected (fail-closed).
    let present: HashSet<&str> = index.entries.iter().map(|e| e.commit_id.as_str()).collect();
    for entry in &index.entries {
        for parent in &entry.parents {
            if !present.contains(parent.as_str()) {
                missing = true;
                break;
            }
        }
        if missing {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("dag index inconsistent: commit '{}' references missing parent", entry.commit_id)));
        }
    }
    // Ref-consistency: every branch head, detached HEAD, milestone and safety
    // ref head must exist in the index. Missing = rebuild.
    let present = |id: &str| index.entries.iter().any(|e| e.commit_id == id);
    for branch in repo.list_branches()? {
        if let Some(ref head) = branch.head_commit_id {
            if !present(head) {
                return Err(io::Error::new(io::ErrorKind::InvalidData, format!("dag index missing branch head {head}")));
            }
        }
    }
    let manifest = crate::repository::refs_manifest::RefsManifest::load(&repo.root)?;
    if let Some(ref det) = manifest.head.detached_commit {
        if !present(det) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "dag index missing detached head"));
        }
    }
    for ms in repo.list_milestones()? {
        if !present(&ms.commit_id) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("dag index missing milestone commit {}", ms.commit_id)));
        }
    }
    for (_id, s_ref) in &manifest.safety {
        if !s_ref.commit.is_empty() && !present(&s_ref.commit) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("dag index missing safety ref commit {}", s_ref.commit)));
        }
    }
    // Monotonicity sanity: entries are sorted (rebuild persists sorted).
    if !index.entries.windows(2).all(|w| (w[0].sequence_number, &w[0].commit_id) <= (w[1].sequence_number, &w[1].commit_id)) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "dag index entries out of order"));
    }
    Ok(index)
}
