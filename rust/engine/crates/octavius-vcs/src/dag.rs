//! Directed Acyclic Graph (DAG) traversal, topological sorting, lane allocation,
//! and lowest common ancestor (LCA) detection for Octavius version history.
//!
//! Replaces timestamp-based ordering with parent-relationship graph topology,
//! supporting multiple version lines, shared ancestry, and merges.

use crate::objects::{CommitObject, DiffSummary};
use crate::repository::Repository;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;

/// Visual node in the history graph for UI rendering.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphNode {
    pub commit_id: String,
    pub parent_ids: Vec<String>,
    pub branch_id: String,
    pub branch_name: String,
    pub branch_color: String,
    pub sequence_number: u64,
    pub message: Option<String>,
    pub created_at: i64,
    /// Vertical or horizontal branch lane index for visual layout
    pub lane: usize,
    /// Whether this commit is the active HEAD of the active branch
    pub is_head: bool,
    /// Whether this commit is on the active branch
    pub is_current_branch: bool,
    /// Associated milestone tags (independent references)
    pub milestones: Vec<String>,
    pub diff_summary: DiffSummary,
}

/// Visual connection in the history graph.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphEdge {
    pub from_commit_id: String,
    pub to_commit_id: String,
    pub is_merge: bool,
}

/// Complete graph view delivered to the frontend Graph tab.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct GraphView {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub active_branch_id: String,
    pub active_commit_id: Option<String>,
}

/// In-memory DAG representation for ancestor queries and layout.
pub struct CommitDag {
    pub commits: HashMap<String, CommitObject>,
    pub children: HashMap<String, Vec<String>>,
}

impl CommitDag {
    pub fn build(commits: Vec<CommitObject>) -> Self {
        let mut commit_map = HashMap::with_capacity(commits.len());
        let mut children = HashMap::new();

        for c in commits {
            for p in &c.parents {
                children.entry(p.clone()).or_insert_with(Vec::new).push(c.id.clone());
            }
            commit_map.insert(c.id.clone(), c);
        }

        Self {
            commits: commit_map,
            children,
        }
    }

    /// Loads all commits from a repository into a DAG.
    pub fn load_from_repo(repo: &Repository) -> io::Result<Self> {
        let commits_dir = repo.root.join("objects/commits");
        let mut commits = Vec::new();

        if let Ok(prefixes) = std::fs::read_dir(commits_dir) {
            for prefix_entry in prefixes.filter_map(|e| e.ok()) {
                if let Ok(files) = std::fs::read_dir(prefix_entry.path()) {
                    for file_entry in files.filter_map(|e| e.ok()) {
                        if let Ok(bytes) = std::fs::read(file_entry.path()) {
                            if let Ok(mut commit) = serde_json::from_slice::<CommitObject>(&bytes) {
                                if commit.id.is_empty() { commit.id = crate::canonical::sha256_hex(&bytes); }
                                if commit.branch_id.is_empty() {
                                    if let Ok(s) = repo.read_summary(&commit.id) {
                                        commit.branch_id = s.branch_id;
                                        commit.sequence_number = s.sequence_number;
                                    }
                                }
                                commits.push(commit);
                            }
                        }
                    }
                }
            }
        }

        Ok(Self::build(commits))
    }

    /// Computes all ancestor commit IDs reachable from a given commit (inclusive).
    pub fn get_ancestors(&self, start_id: &str) -> HashSet<String> {
        let mut ancestors = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(start_id.to_string());

        while let Some(current) = queue.pop_front() {
            if ancestors.insert(current.clone()) {
                if let Some(commit) = self.commits.get(&current) {
                    for parent in &commit.parents {
                        queue.push_back(parent.clone());
                    }
                }
            }
        }

        ancestors
    }

    /// Computes topological generation / depth for all commits (0 for root commits).
    pub fn compute_generations(&self) -> HashMap<String, usize> {
        let mut in_degree: HashMap<String, usize> = HashMap::new();
        for (id, commit) in &self.commits {
            in_degree.insert(id.clone(), commit.parents.len());
        }

        let mut queue = VecDeque::new();
        let mut generations = HashMap::new();

        for (id, &deg) in &in_degree {
            if deg == 0 {
                queue.push_back(id.clone());
                generations.insert(id.clone(), 0);
            }
        }

        while let Some(curr_id) = queue.pop_front() {
            let curr_gen = generations.get(&curr_id).copied().unwrap_or(0);

            if let Some(children) = self.children.get(&curr_id) {
                for child_id in children {
                    let child_gen = generations.entry(child_id.clone()).or_insert(0);
                    *child_gen = (*child_gen).max(curr_gen + 1);

                    let deg = in_degree.get_mut(child_id).unwrap();
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(child_id.clone());
                    }
                }
            }
        }

        generations
    }

    /// Finds the Lowest Common Ancestor (LCA) between commit A and commit B.
    /// Handles merges and criss-cross histories safely by selecting the maximal common
    /// ancestor in the poset, breaking any remaining ties by topological generation
    /// and lexicographical ordering.
    pub fn find_lca(&self, commit_a: &str, commit_b: &str) -> Option<String> {
        if commit_a == commit_b {
            return Some(commit_a.to_string());
        }

        let ancestors_a = self.get_ancestors(commit_a);
        let ancestors_b = self.get_ancestors(commit_b);

        let common: Vec<String> = ancestors_a.intersection(&ancestors_b).cloned().collect();
        if common.is_empty() {
            return None;
        }

        // Filter out any common ancestor that is an ancestor of another common ancestor
        let mut maximal_common = Vec::new();
        for c in &common {
            let is_ancestor_of_other = common.iter().any(|other| {
                if other != c {
                    self.get_ancestors(other).contains(c)
                } else {
                    false
                }
            });
            if !is_ancestor_of_other {
                maximal_common.push(c.clone());
            }
        }

        let generations = self.compute_generations();

        // Among maximal common ancestors, pick greatest generation, then smallest commit_id
        maximal_common.into_iter().max_by(|a, b| {
            let gen_a = generations.get(a).copied().unwrap_or(0);
            let gen_b = generations.get(b).copied().unwrap_or(0);
            gen_a.cmp(&gen_b).then_with(|| a.cmp(b))
        })
    }

    /// Computes visual graph layout with topological ordering, lane allocation,
    /// and milestone indicators.
    pub fn generate_graph_view(
        &self,
        repo: &Repository,
        active_branch_id: &str,
    ) -> io::Result<GraphView> {
        let branches = repo.list_branches()?;
        let branch_map: HashMap<String, crate::objects::BranchRef> =
            branches.into_iter().map(|b| (b.id.clone(), b)).collect();

        let milestones = repo.list_milestones()?;
        let mut milestone_map: HashMap<String, Vec<String>> = HashMap::new();
        for m in milestones {
            milestone_map
                .entry(m.commit_id.clone())
                .or_default()
                .push(m.name);
        }

        let active_branch = branch_map.get(active_branch_id);
        let active_commit_id = active_branch.and_then(|b| b.head_commit_id.clone());

        let active_branch_ancestors = if let Some(head) = &active_commit_id {
            self.get_ancestors(head)
        } else {
            HashSet::new()
        };

        // Topological ordering
        let generations = self.compute_generations();
        let mut commit_list: Vec<&CommitObject> = self.commits.values().collect();
        // Sort newest first: descending by generation, then descending by created_at
        commit_list.sort_by(|a, b| {
            let gen_a = generations.get(&a.id).copied().unwrap_or(0);
            let gen_b = generations.get(&b.id).copied().unwrap_or(0);
            gen_b.cmp(&gen_a).then(b.created_at.cmp(&a.created_at))
        });

        // Lane allocation
        let mut branch_lanes: HashMap<String, usize> = HashMap::new();
        // Active and main branch get lane 0
        branch_lanes.insert(active_branch_id.to_string(), 0);
        branch_lanes.insert("main".to_string(), 0);
        let mut next_lane = 1;

        let mut nodes = Vec::new();
        let mut edges = Vec::new();

        for commit in commit_list {
            let lane = *branch_lanes.entry(commit.branch_id.clone()).or_insert_with(|| {
                let l = next_lane;
                next_lane += 1;
                l
            });

            let b_meta = branch_map.get(&commit.branch_id);
            let branch_name = b_meta.map(|b| b.name.clone()).unwrap_or_else(|| commit.branch_id.clone());
            let branch_color = b_meta.map(|b| b.color.clone()).unwrap_or_else(|| "#7C6AFE".to_string());

            let is_head = active_commit_id.as_deref() == Some(&commit.id);
            let is_current = active_branch_ancestors.contains(&commit.id);
            let ms = milestone_map.get(&commit.id).cloned().unwrap_or_default();

            // Load diff summary if available
            let summary = repo.read_summary(&commit.id).ok();
            let diff_summary = summary.map(|s| s.diff_summary).unwrap_or_default();

            nodes.push(GraphNode {
                commit_id: commit.id.clone(),
                parent_ids: commit.parents.clone(),
                branch_id: commit.branch_id.clone(),
                branch_name,
                branch_color,
                sequence_number: commit.sequence_number,
                message: commit.message.clone(),
                created_at: commit.created_at,
                lane,
                is_head,
                is_current_branch: is_current,
                milestones: ms,
                diff_summary,
            });

            for (idx, parent_id) in commit.parents.iter().enumerate() {
                edges.push(GraphEdge {
                    from_commit_id: commit.id.clone(),
                    to_commit_id: parent_id.clone(),
                    is_merge: idx > 0,
                });
            }
        }

        Ok(GraphView {
            nodes,
            edges,
            active_branch_id: active_branch_id.to_string(),
            active_commit_id,
        })
    }
}

/// Finds the Lowest Common Ancestor (merge base) between two commits in the repository.
pub fn find_merge_base(repo: &Repository, commit_a: &str, commit_b: &str) -> io::Result<Option<String>> {
    let dag = CommitDag::load_from_repo(repo)?;
    Ok(dag.find_lca(commit_a, commit_b))
}

/// Computes all ancestor commit IDs for a commit in the repository.
pub fn all_ancestors(repo: &Repository, start_id: &str) -> io::Result<HashSet<String>> {
    let dag = CommitDag::load_from_repo(repo)?;
    Ok(dag.get_ancestors(start_id))
}

/// Generates the complete DAG graph view for the active branch in the repository.
pub fn generate_graph_view(repo: &Repository) -> io::Result<GraphView> {
    let dag = CommitDag::load_from_repo(repo)?;
    let head = repo.get_head_branch()?;
    dag.generate_graph_view(repo, &head.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_commit(id: &str, parents: Vec<&str>, branch: &str, ts: i64) -> CommitObject {
        CommitObject {
            format: crate::objects::FORMAT_COMMIT.to_string(), schema_version: 1,
            id: id.to_string(), parents: parents.into_iter().map(|s| s.to_string()).collect(),
            snapshot_id: format!("snap-{id}"), sequence_number: 1, created_at: ts,
            message: Some(id.to_string()), author: None, project_schema_version: 1,
            application_version: "0.1.0".to_string(), branch_id: branch.to_string(),
            render_manifest_id: None, order_decisions_id: None,
        }
    }

    #[test]
    fn lca_linear_history() {
        let c1 = dummy_commit("c1", vec![], "main", 1000);
        let c2 = dummy_commit("c2", vec!["c1"], "main", 2000);
        let c3 = dummy_commit("c3", vec!["c2"], "main", 3000);

        let dag = CommitDag::build(vec![c1, c2, c3]);
        assert_eq!(dag.find_lca("c2", "c3"), Some("c2".to_string()));
        assert_eq!(dag.find_lca("c1", "c3"), Some("c1".to_string()));
    }

    #[test]
    fn lca_diverged_branches() {
        //   c1
        //  /  \
        // c2   c3
        let c1 = dummy_commit("c1", vec![], "main", 1000);
        let c2 = dummy_commit("c2", vec!["c1"], "main", 2000);
        let c3 = dummy_commit("c3", vec!["c1"], "feature", 2500);

        let dag = CommitDag::build(vec![c1, c2, c3]);
        assert_eq!(dag.find_lca("c2", "c3"), Some("c1".to_string()));
    }

    #[test]
    fn lca_after_merge() {
        //   c1
        //  /  \
        // c2   c3
        //  \  /
        //   c4 (merge)
        //   |
        //   c5
        let c1 = dummy_commit("c1", vec![], "main", 1000);
        let c2 = dummy_commit("c2", vec!["c1"], "main", 2000);
        let c3 = dummy_commit("c3", vec!["c1"], "alt", 2500);
        let c4 = dummy_commit("c4", vec!["c2", "c3"], "main", 3000);
        let c5 = dummy_commit("c5", vec!["c4"], "main", 4000);

        let dag = CommitDag::build(vec![c1, c2, c3, c4, c5]);
        assert_eq!(dag.find_lca("c3", "c5"), Some("c3".to_string()));
        assert_eq!(dag.find_lca("c2", "c5"), Some("c2".to_string()));
    }
}
