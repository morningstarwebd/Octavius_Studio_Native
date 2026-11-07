//! Unique Maximal Common Ancestor (MCA) tests conforming to §9.6, §C5, and Invariant I13.

use octavius_vcs::dag::CommitDag;
use octavius_vcs::merge::merge_base::{find_unique_merge_base, MergeBaseResult};
use octavius_vcs::objects::CommitObject;

fn make_commit(id: &str, parents: Vec<&str>) -> CommitObject {
    CommitObject {
        format: "octavius.commit".to_string(),
        schema_version: 1,
        id: id.to_string(),
        parents: parents.into_iter().map(|s| s.to_string()).collect(),
        snapshot_id: format!("snap_{id}"),
        message: None,
        author: None,
        sequence_number: 1,
        created_at: 0,
        project_schema_version: 1,
        application_version: "1.0".to_string(),
        branch_id: "main".to_string(),
        render_manifest_id: None,
        order_decisions_id: None,
    }
}

#[test]
fn test_unique_merge_base_linear_and_branch() {
    // A -> B -> C (ours)
    //        \-> D (theirs)
    let commits = vec![
        make_commit("A", vec![]),
        make_commit("B", vec!["A"]),
        make_commit("C", vec!["B"]),
        make_commit("D", vec!["B"]),
    ];
    let dag = CommitDag::build(commits);

    let res = find_unique_merge_base(&dag, "C", "D");
    assert_eq!(res, MergeBaseResult::Unique("B".to_string()));
}

#[test]
fn test_unrelated_histories_refusal() {
    // A -> B (ours)
    // C -> D (theirs, disconnected)
    let commits = vec![
        make_commit("A", vec![]),
        make_commit("B", vec!["A"]),
        make_commit("C", vec![]),
        make_commit("D", vec!["C"]),
    ];
    let dag = CommitDag::build(commits);

    let res = find_unique_merge_base(&dag, "B", "D");
    assert_eq!(res, MergeBaseResult::UnrelatedHistories);
}

#[test]
fn test_criss_cross_ambiguous_merge_base_refusal() {
    // Classic criss-cross DAG:
    // A -> B1 -> M1 (parents B1, B2)
    //   \-> B2 -> M2 (parents B1, B2)
    let commits = vec![
        make_commit("A", vec![]),
        make_commit("B1", vec!["A"]),
        make_commit("B2", vec!["A"]),
        make_commit("M1", vec!["B1", "B2"]),
        make_commit("M2", vec!["B1", "B2"]),
    ];
    let dag = CommitDag::build(commits);

    let res = find_unique_merge_base(&dag, "M1", "M2");
    assert_eq!(
        res,
        MergeBaseResult::AmbiguousMergeBase {
            candidates: vec!["B1".to_string(), "B2".to_string()]
        }
    );
}
