//! Base-relative entity presence merge table conforming to §5.5 and §7.4.

use std::collections::{BTreeSet, HashMap};
use super::conflict::{ConflictKind, ConflictSide, MergeConflict};

pub struct MembershipMergeResult<T> {
    pub entities: HashMap<String, T>,
    pub order: Option<Vec<String>>,
    pub conflicts: Vec<MergeConflict>,
}

pub fn merge_membership<T, F, M>(
    base: &HashMap<String, T>,
    ours: &HashMap<String, T>,
    theirs: &HashMap<String, T>,
    entity_type: &str,
    eq_fn: F,
    merge_fn: M,
) -> MembershipMergeResult<T>
where
    T: Clone,
    F: Fn(&T, &T) -> bool,
    M: Fn(&str, Option<&T>, &T, &T) -> (T, Vec<MergeConflict>),
{
    let mut all_ids = BTreeSet::new();
    for k in base.keys() {
        all_ids.insert(k.clone());
    }
    for k in ours.keys() {
        all_ids.insert(k.clone());
    }
    for k in theirs.keys() {
        all_ids.insert(k.clone());
    }

    let mut entities = HashMap::new();
    let mut conflicts = Vec::new();

    for id in all_ids {
        let b = base.get(&id);
        let o = ours.get(&id);
        let t = theirs.get(&id);

        match (b, o, t) {
            (None, None, None) => {}

            // Additions:
            (None, Some(o_val), None) => {
                entities.insert(id, o_val.clone());
            }
            (None, None, Some(t_val)) => {
                entities.insert(id, t_val.clone());
            }
            (None, Some(o_val), Some(t_val)) => {
                if eq_fn(o_val, t_val) {
                    entities.insert(id, o_val.clone());
                } else {
                    let (merged_entity, sub_conflicts) = merge_fn(&id, None, o_val, t_val);
                    entities.insert(id, merged_entity);
                    conflicts.extend(sub_conflicts);
                }
            }

            // Removals (clean deletion when unchanged on opposite side):
            (Some(b_val), None, Some(t_val)) if eq_fn(b_val, t_val) => {
                // Ours deleted, theirs untouched => deleted!
            }
            (Some(b_val), Some(o_val), None) if eq_fn(b_val, o_val) => {
                // Theirs deleted, ours untouched => deleted!
            }
            (Some(_), None, None) => {
                // Both deleted cleanly => deleted!
            }

            // Deletion against modification => conflict:
            (Some(_), None, Some(_)) => {
                let mut c = MergeConflict::new(
                    entity_type,
                    entity_type,
                    &id,
                    ConflictKind::ModifiedDeleted,
                    ConflictSide::Ours,
                    1,
                    format!("Entity {} was deleted in ours but modified in theirs", id),
                );
                c.theirs_value = None;
                conflicts.push(c);
            }
            (Some(_), Some(_), None) => {
                let mut c = MergeConflict::new(
                    entity_type,
                    entity_type,
                    &id,
                    ConflictKind::ModifiedDeleted,
                    ConflictSide::Theirs,
                    1,
                    format!("Entity {} was modified in ours but deleted in theirs", id),
                );
                c.ours_value = None;
                conflicts.push(c);
            }

            // Present on all three sides:
            (Some(b_val), Some(o_val), Some(t_val)) => {
                let b_o_eq = eq_fn(b_val, o_val);
                let b_t_eq = eq_fn(b_val, t_val);

                match (b_o_eq, b_t_eq) {
                    (true, true) => {
                        entities.insert(id, b_val.clone());
                    }
                    (false, true) => {
                        entities.insert(id, o_val.clone());
                    }
                    (true, false) => {
                        entities.insert(id, t_val.clone());
                    }
                    (false, false) => {
                        if eq_fn(o_val, t_val) {
                            entities.insert(id, o_val.clone());
                        } else {
                            let (merged_entity, sub_conflicts) =
                                merge_fn(&id, Some(b_val), o_val, t_val);
                            entities.insert(id, merged_entity);
                            conflicts.extend(sub_conflicts);
                        }
                    }
                }
            }
        }
    }

    conflicts.sort_by(super::conflict::conflict_order_key);

    MembershipMergeResult {
        entities,
        order: None,
        conflicts,
    }
}
