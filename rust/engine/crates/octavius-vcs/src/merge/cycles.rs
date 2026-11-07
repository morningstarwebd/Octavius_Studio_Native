//! Tarjan's Strongly Connected Components (SCC) and reachability conforming to §7.3.1.

use std::collections::{BTreeSet, HashMap, HashSet};

pub fn find_scc_cycle_members(
    adj: &HashMap<String, BTreeSet<String>>,
    cycle_members: &mut HashSet<String>,
) {
    let mut index = 0;
    let mut stack = Vec::new();
    let mut indices = HashMap::new();
    let mut lowlink = HashMap::new();
    let mut on_stack = HashSet::new();

    for node in adj.keys() {
        if !indices.contains_key(node.as_str()) {
            strongconnect(
                node,
                adj,
                &mut index,
                &mut stack,
                &mut indices,
                &mut lowlink,
                &mut on_stack,
                cycle_members,
            );
        }
    }
}

fn strongconnect<'a>(
    node: &'a str,
    adj: &'a HashMap<String, BTreeSet<String>>,
    index: &mut usize,
    stack: &mut Vec<&'a str>,
    indices: &mut HashMap<&'a str, usize>,
    lowlink: &mut HashMap<&'a str, usize>,
    on_stack: &mut HashSet<&'a str>,
    cycle_members: &mut HashSet<String>,
) {
    indices.insert(node, *index);
    lowlink.insert(node, *index);
    *index += 1;
    stack.push(node);
    on_stack.insert(node);

    if let Some(neighbors) = adj.get(node) {
        for next in neighbors {
            let next_str = next.as_str();
            if !indices.contains_key(next_str) {
                strongconnect(
                    next_str,
                    adj,
                    index,
                    stack,
                    indices,
                    lowlink,
                    on_stack,
                    cycle_members,
                );
                let next_low = lowlink[next_str];
                let node_low = lowlink.get_mut(node).unwrap();
                *node_low = (*node_low).min(next_low);
            } else if on_stack.contains(next_str) {
                let next_idx = indices[next_str];
                let node_low = lowlink.get_mut(node).unwrap();
                *node_low = (*node_low).min(next_idx);
            }
        }
    }

    if lowlink[node] == indices[node] {
        let mut scc = Vec::new();
        while let Some(w) = stack.pop() {
            on_stack.remove(w);
            scc.push(w);
            if w == node {
                break;
            }
        }
        let is_cycle = scc.len() > 1
            || (scc.len() == 1
                && adj
                    .get(scc[0])
                    .map(|n| n.contains(scc[0]))
                    .unwrap_or(false));
        if is_cycle {
            for m in scc {
                cycle_members.insert(m.to_string());
            }
        }
    }
}

pub fn dfs_reachable(
    curr: &str,
    adj: &HashMap<String, BTreeSet<String>>,
    visited: &mut HashSet<String>,
) {
    if let Some(neighbors) = adj.get(curr) {
        for n in neighbors {
            if visited.insert(n.clone()) {
                dfs_reachable(n, adj, visited);
            }
        }
    }
}
