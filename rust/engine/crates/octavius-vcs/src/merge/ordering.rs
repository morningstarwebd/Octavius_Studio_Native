//! Normative ordered-sequence merge algorithm conforming to §7.3.1, §20.10, and §20.11.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use sha2::{Digest, Sha256};
use super::conflict::{ConflictKind, ConflictSide, MergeConflict};
use super::cycles::{dfs_reachable, find_scc_cycle_members};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderOrigin {
    UserReorder,
    SynthesisedConvention,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderDecision {
    pub collection: String,
    pub anchor_prev: Option<String>,
    pub anchor_next: Option<String>,
    pub ours_ids: Vec<String>,
    pub theirs_ids: Vec<String>,
    pub reason: String,
    pub parent_order: String,
}

impl OrderDecision {
    pub fn compute_id(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.collection.as_bytes());
        hasher.update(self.anchor_prev.as_deref().unwrap_or("").as_bytes());
        hasher.update(self.anchor_next.as_deref().unwrap_or("").as_bytes());
        hasher.update(self.reason.as_bytes());
        hasher.update(self.parent_order.as_bytes());
        for id in &self.ours_ids { hasher.update(id.as_bytes()); }
        for id in &self.theirs_ids { hasher.update(id.as_bytes()); }
        hex::encode(hasher.finalize())
    }
}

pub struct OrderedSequenceResult {
    pub order: Vec<String>,
    pub conflicts: Vec<MergeConflict>,
    pub decisions: Vec<OrderDecision>,
    pub origin: OrderOrigin,
}

impl OrderedSequenceResult {
    pub fn decisions_id(&self) -> Option<String> {
        if self.decisions.is_empty() { return None; }
        let mut sorted = self.decisions.clone();
        sorted.sort_by(|a, b| {
            a.collection.cmp(&b.collection)
                .then_with(|| a.anchor_prev.cmp(&b.anchor_prev))
                .then_with(|| a.anchor_next.cmp(&b.anchor_next))
                .then_with(|| a.reason.cmp(&b.reason))
                .then_with(|| a.parent_order.cmp(&b.parent_order))
                .then_with(|| a.ours_ids.cmp(&b.ours_ids))
                .then_with(|| a.theirs_ids.cmp(&b.theirs_ids))
                .then_with(|| a.compute_id().cmp(&b.compute_id()))
        });
        sorted.dedup();
        let mut hasher = Sha256::new();
        for d in sorted { hasher.update(d.compute_id().as_bytes()); }
        Some(hex::encode(hasher.finalize()))
    }
}

pub fn merge_sequence(
    collection: &str,
    base: &[String],
    ours: &[String],
    theirs: &[String],
) -> OrderedSequenceResult {
    if base == ours {
        return OrderedSequenceResult {
            order: theirs.to_vec(),
            conflicts: Vec::new(),
            decisions: Vec::new(),
            origin: OrderOrigin::UserReorder,
        };
    }
    if base == theirs || ours == theirs {
        return OrderedSequenceResult {
            order: ours.to_vec(),
            conflicts: Vec::new(),
            decisions: Vec::new(),
            origin: OrderOrigin::UserReorder,
        };
    }

    let b_set: HashSet<&str> = base.iter().map(|s| s.as_str()).collect();
    let o_set: HashSet<&str> = ours.iter().map(|s| s.as_str()).collect();
    let t_set: HashSet<&str> = theirs.iter().map(|s| s.as_str()).collect();

    let common_o: Vec<String> = ours.iter().filter(|id| b_set.contains(id.as_str()) && t_set.contains(id.as_str())).cloned().collect();
    let common_t: Vec<String> = theirs.iter().filter(|id| b_set.contains(id.as_str()) && o_set.contains(id.as_str())).cloned().collect();

    let mut adj: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut in_degree: HashMap<String, usize> = HashMap::new();
    for id in &common_o {
        adj.entry(id.clone()).or_default();
        in_degree.entry(id.clone()).or_insert(0);
    }

    for win in common_o.windows(2) {
        if adj.get_mut(&win[0]).unwrap().insert(win[1].clone()) {
            *in_degree.get_mut(&win[1]).unwrap() += 1;
        }
    }
    for win in common_t.windows(2) {
        if adj.get_mut(&win[0]).unwrap().insert(win[1].clone()) {
            *in_degree.get_mut(&win[1]).unwrap() += 1;
        }
    }

    let b_idx: HashMap<&str, usize> = base.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let o_idx: HashMap<&str, usize> = ours.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let t_idx: HashMap<&str, usize> = theirs.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();

    let mut cycle_members = HashSet::new();
    find_scc_cycle_members(&adj, &mut cycle_members);

    let mut blocked = HashSet::new();
    for c in &cycle_members { dfs_reachable(c, &adj, &mut blocked); }
    for c in &cycle_members { blocked.remove(c); }

    let mut zero_deg = BTreeSet::new();
    for (id, deg) in &in_degree {
        if *deg == 0 && !cycle_members.contains(id) && !blocked.contains(id) {
            zero_deg.insert((b_idx.get(id.as_str()).copied().unwrap_or(usize::MAX),
                             o_idx.get(id.as_str()).copied().unwrap_or(usize::MAX),
                             t_idx.get(id.as_str()).copied().unwrap_or(usize::MAX),
                             id.clone()));
        }
    }

    let mut common_order = Vec::new();
    while let Some((_, _, _, u)) = zero_deg.pop_first() {
        common_order.push(u.clone());
        if let Some(neighbors) = adj.get(&u) {
            for v in neighbors {
                if cycle_members.contains(v) || blocked.contains(v) { continue; }
                let deg = in_degree.get_mut(v).unwrap();
                *deg -= 1;
                if *deg == 0 {
                    zero_deg.insert((b_idx.get(v.as_str()).copied().unwrap_or(usize::MAX),
                                     o_idx.get(v.as_str()).copied().unwrap_or(usize::MAX),
                                     t_idx.get(v.as_str()).copied().unwrap_or(usize::MAX),
                                     v.clone()));
                }
            }
        }
    }

    let mut conflicts = Vec::new();
    if !cycle_members.is_empty() {
        let mut cyc_vec: Vec<String> = cycle_members.into_iter().collect();
        let mut blk_vec: Vec<String> = blocked.into_iter().collect();
        cyc_vec.sort();
        blk_vec.sort();
        let mut c = MergeConflict::new(
            collection, "ordered_sequence", &cyc_vec[0],
            ConflictKind::OrderConflict, ConflictSide::Both, 1,
            format!("Contradictory reordering cycle in {}", collection),
        );
        c.cycle_ids = cyc_vec;
        c.deferred_ids = blk_vec;
        conflicts.push(c);
    }

    let pos_map: HashMap<&str, usize> = common_order.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let mut decisions = Vec::new();
    let mut origin = OrderOrigin::UserReorder;

    let (final_order, add_conflicts, mut add_decisions) = resolve_additions(
        collection, ours, theirs, &common_order, &pos_map, &b_set,
    );
    conflicts.extend(add_conflicts);
    if !add_decisions.is_empty() {
        origin = OrderOrigin::SynthesisedConvention;
        decisions.append(&mut add_decisions);
    }

    OrderedSequenceResult {
        order: final_order,
        conflicts,
        decisions,
        origin,
    }
}

fn resolve_additions(
    collection: &str,
    ours: &[String],
    theirs: &[String],
    common: &[String],
    pos_map: &HashMap<&str, usize>,
    b_set: &HashSet<&str>,
) -> (Vec<String>, Vec<MergeConflict>, Vec<OrderDecision>) {
    let mut conflicts = Vec::new();
    let mut decisions = Vec::new();
    let mut o_anchors = HashMap::new();
    let mut t_anchors = HashMap::new();
    scan_anchors(ours, pos_map, &mut o_anchors);
    scan_anchors(theirs, pos_map, &mut t_anchors);

    let o_added: Vec<String> = ours.iter().filter(|s| !b_set.contains(s.as_str())).cloned().collect();
    let t_added: Vec<String> = theirs.iter().filter(|s| !b_set.contains(s.as_str())).cloned().collect();
    let mut slots: BTreeMap<(Option<usize>, Option<usize>), (Vec<String>, Vec<String>)> = BTreeMap::new();
    let mut handled = HashSet::new();

    for id in &o_added {
        if t_added.contains(id) {
            handled.insert(id.clone());
            let (o_p, o_n) = o_anchors.get(id).cloned().unwrap_or((None, None));
            let (t_p, t_n) = t_anchors.get(id).cloned().unwrap_or((None, None));
            let o_slot = (o_p.as_deref().and_then(|p| pos_map.get(p)).copied(),
                          o_n.as_deref().and_then(|n| pos_map.get(n)).copied());
            let t_slot = (t_p.as_deref().and_then(|p| pos_map.get(p)).copied(),
                          t_n.as_deref().and_then(|n| pos_map.get(n)).copied());
            if o_slot == t_slot {
                slots.entry(o_slot).or_default().0.push(id.clone());
            } else {
                conflicts.push(MergeConflict::new(
                    collection, "ordered_sequence", id, ConflictKind::OrderAmbiguous, ConflictSide::Both, 1,
                    format!("Ambiguous anchor positions for addition {}", id),
                ));
            }
        } else {
            let (p, n) = o_anchors.get(id).cloned().unwrap_or((None, None));
            let slot = (p.as_deref().and_then(|p| pos_map.get(p)).copied(),
                        n.as_deref().and_then(|n| pos_map.get(n)).copied());
            slots.entry(slot).or_default().0.push(id.clone());
        }
    }

    for id in &t_added {
        if !handled.contains(id) {
            let (p, n) = t_anchors.get(id).cloned().unwrap_or((None, None));
            let slot = (p.as_deref().and_then(|p| pos_map.get(p)).copied(),
                        n.as_deref().and_then(|n| pos_map.get(n)).copied());
            slots.entry(slot).or_default().1.push(id.clone());
        }
    }

    let mut result = Vec::new();
    if let Some((o_items, t_items)) = slots.remove(&(None, Some(0))) {
        record_decision(collection, None, common.first().cloned(), &o_items, &t_items, &mut decisions);
        result.extend(o_items);
        result.extend(t_items);
    }

    for (idx, id) in common.iter().enumerate() {
        result.push(id.clone());
        let slot_exact = (Some(idx), if idx + 1 < common.len() { Some(idx + 1) } else { None });
        if let Some((o_items, t_items)) = slots.remove(&slot_exact) {
            record_decision(collection, Some(id.clone()), common.get(idx + 1).cloned(), &o_items, &t_items, &mut decisions);
            result.extend(o_items);
            result.extend(t_items);
        }
    }

    for ((p_idx, n_idx), (o_items, t_items)) in slots {
        let p_id = p_idx.and_then(|i| common.get(i)).cloned();
        let n_id = n_idx.and_then(|i| common.get(i)).cloned();
        record_decision(collection, p_id, n_id, &o_items, &t_items, &mut decisions);
        result.extend(o_items);
        result.extend(t_items);
    }

    (result, conflicts, decisions)
}

fn scan_anchors(seq: &[String], pos_map: &HashMap<&str, usize>, out: &mut HashMap<String, (Option<String>, Option<String>)>) {
    let mut last_survivor: Option<String> = None;
    for (i, id) in seq.iter().enumerate() {
        if pos_map.contains_key(id.as_str()) {
            last_survivor = Some(id.clone());
        } else {
            let next_survivor = seq[i + 1..].iter().find(|s| pos_map.contains_key(s.as_str())).cloned();
            out.insert(id.clone(), (last_survivor.clone(), next_survivor));
        }
    }
}

fn record_decision(
    collection: &str,
    anchor_prev: Option<String>,
    anchor_next: Option<String>,
    ours_ids: &[String],
    theirs_ids: &[String],
    decisions: &mut Vec<OrderDecision>,
) {
    if !ours_ids.is_empty() && !theirs_ids.is_empty() {
        decisions.push(OrderDecision {
            collection: collection.to_string(),
            anchor_prev,
            anchor_next,
            ours_ids: ours_ids.to_vec(),
            theirs_ids: theirs_ids.to_vec(),
            reason: "same_anchor_insertion".to_string(),
            parent_order: "ours_then_theirs".to_string(),
        });
    }
}
