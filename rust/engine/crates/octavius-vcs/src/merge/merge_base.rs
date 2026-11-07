//! Unique Maximal Common Ancestor (MCA) calculation conforming to §9.6, §C5, and Invariant I13.

use crate::dag::CommitDag;
use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergeBaseResult {
    Unique(String),
    AmbiguousMergeBase { candidates: Vec<String> },
    UnrelatedHistories,
}

#[derive(Error, Debug, PartialEq, Eq)]
pub enum MergeBaseError {
    #[error("Ambiguous merge base; multiple maximal common ancestors: {candidates:?}")]
    AmbiguousMergeBase { candidates: Vec<String> },
    #[error("Unrelated histories; no common ancestor found between {commit_a} and {commit_b}")]
    UnrelatedHistories { commit_a: String, commit_b: String },
}

pub fn find_unique_merge_base(dag: &CommitDag, commit_a: &str, commit_b: &str) -> MergeBaseResult {
    if commit_a == commit_b {
        return MergeBaseResult::Unique(commit_a.to_string());
    }

    let ancestors_a = dag.get_ancestors(commit_a);
    let ancestors_b = dag.get_ancestors(commit_b);

    let common: Vec<String> = ancestors_a.intersection(&ancestors_b).cloned().collect();
    if common.is_empty() {
        return MergeBaseResult::UnrelatedHistories;
    }

    // Find all maximal common ancestors (not an ancestor of any other common ancestor)
    let mut maximal_common = Vec::new();
    for c in &common {
        let is_ancestor_of_other = common.iter().any(|other| {
            if other != c {
                dag.get_ancestors(other).contains(c)
            } else {
                false
            }
        });
        if !is_ancestor_of_other {
            maximal_common.push(c.clone());
        }
    }

    maximal_common.sort();

    match maximal_common.len() {
        0 => MergeBaseResult::UnrelatedHistories,
        1 => MergeBaseResult::Unique(maximal_common.remove(0)),
        _ => MergeBaseResult::AmbiguousMergeBase {
            candidates: maximal_common,
        },
    }
}
