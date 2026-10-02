//! The per-tab model ring (C25, §5.2).
//!
//! **Why this exists.** `runtime.rs:56` holds exactly **one** `Observation`. One
//! model means there is no diff base, so "what changed?" can only be answered by
//! re-reading the whole page and comparing it to nothing. It also means
//! `requiresFreshObservation` - declared at `runtime/agent-tasks.ts:348-370` and
//! read by nothing - has no state to consult.
//!
//! So the recent models are kept here, per tab, in a small ring. The ring is
//! small on purpose: the diff base is the *previous* model, so holding more than
//! two buys nothing and costs memory on a session with twenty tabs open.
//!
//! ## Why the ring is keyed by page state
//!
//! Entries are dropped when the page state moves on, because refs from a previous
//! document are dead. A diff across a navigation is not "everything changed" - it
//! is not a comparison at all, and reporting it that way is the D3 storm arriving
//! by a different route.

use super::model::PageModel;
use std::collections::HashMap;

/// How many models to keep per tab. The previous one plus the current one.
pub const RING_SIZE: usize = 2;

#[derive(Debug, Default)]
pub struct ModelCache {
    /// tabId -> newest first.
    rings: HashMap<String, Vec<PageModel>>,
}

impl ModelCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a model as the newest for its tab.
    ///
    /// A model whose `state_id` differs from the ring's newest is the start of a
    /// new document, so the ring is **cleared** rather than appended to. The old
    /// entries describe refs that no longer exist.
    pub fn put(&mut self, model: PageModel) {
        let ring = self.rings.entry(model.tab.id.clone()).or_default();
        if ring.first().map(|m| m.page.state_id.as_str()) != Some(model.page.state_id.as_str()) {
            ring.clear();
        }
        ring.insert(0, model);
        ring.truncate(RING_SIZE);
    }

    /// The newest model for a tab.
    pub fn current(&self, tab_id: &str) -> Option<&PageModel> {
        self.rings.get(tab_id).and_then(|ring| ring.first())
    }

    /// The model before the current one: **the diff base**.
    pub fn previous(&self, tab_id: &str) -> Option<&PageModel> {
        self.rings.get(tab_id).and_then(|ring| ring.get(1))
    }

    /// The base a diff should be taken against.
    ///
    /// `None` when there is no comparable predecessor: either this is the first
    /// perceive, or the page navigated. Both mean "report everything as new",
    /// which is a different and much more honest answer than a fabricated diff.
    pub fn diff_base(&self, tab_id: &str) -> Option<&PageModel> {
        let ring = self.rings.get(tab_id)?;
        let current = ring.first()?;
        let previous = ring.get(1)?;
        if current.page.state_id == previous.page.state_id {
            Some(previous)
        } else {
            None
        }
    }

    /// Whether a fresh observation is required before acting on a ref.
    ///
    /// True when the cache has no model for the tab, when the model is older than
    /// the page state the caller holds, or when the model was truncated so badly
    /// that a ref it issued may not be in it.
    pub fn requires_fresh_observation(&self, tab_id: &str, page_state_id: &str) -> bool {
        match self.current(tab_id) {
            None => true,
            Some(model) => model.page.state_id != page_state_id || model.budget.truncated,
        }
    }

    /// Forget a tab. Called on close, and on session teardown.
    pub fn forget(&mut self, tab_id: &str) {
        self.rings.remove(tab_id);
    }

    /// Forget every tab. Called when the whole session is reset.
    pub fn clear(&mut self) {
        self.rings.clear();
    }

    pub fn tab_count(&self) -> usize {
        self.rings.len()
    }

    pub fn len_for(&self, tab_id: &str) -> usize {
        self.rings.get(tab_id).map(Vec::len).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::model::{Budget, PageRef, TabRef};

    fn model(tab: &str, state: &str, ref_name: &str) -> PageModel {
        PageModel {
            tab: TabRef { id: tab.to_string(), index: 0, total: 1 },
            page: PageRef { state_id: state.to_string(), ..PageRef::default() },
            interactive: vec![crate::browser::perception::model::PageElement {
                r#ref: ref_name.to_string(),
                role: "link".to_string(),
                name: Some(ref_name.to_string()),
                value: None,
                credential: crate::browser::perception::model::CredentialClass::None,
                actions: vec!["click".to_string()],
                enabled: true,
                visible: true,
                confidence: crate::browser::perception::model::Confidence::High,
                bounds: None,
                frame_id: None,
                ordinal: None,
            }],
            ..PageModel::default()
        }
    }

    #[test]
    fn the_first_perceive_has_no_diff_base() {
        let mut cache = ModelCache::new();
        cache.put(model("t1", "page-0", "e1"));
        assert!(cache.diff_base("t1").is_none(), "the first model cannot be a diff base");
        assert!(cache.current("t1").is_some());
    }

    #[test]
    fn the_second_perceive_has_the_first_as_its_diff_base() {
        let mut cache = ModelCache::new();
        cache.put(model("t1", "page-0", "e1"));
        cache.put(model("t1", "page-0", "e1"));
        assert_eq!(cache.diff_base("t1").map(|m| m.interactive[0].r#ref.as_str()), Some("e1"));
    }

    #[test]
    fn a_navigation_clears_the_ring_and_removes_the_diff_base() {
        // The D3 storm by another route: comparing across a navigation reports
        // the whole new document as added-and-removed.
        let mut cache = ModelCache::new();
        cache.put(model("t1", "page-0", "e1"));
        cache.put(model("t1", "page-0", "e1"));
        assert!(cache.diff_base("t1").is_some());
        cache.put(model("t1", "page-1", "e1"));
        assert!(cache.diff_base("t1").is_none(), "a new document must have no diff base");
        assert_eq!(cache.len_for("t1"), 1, "the old entries should be gone, not kept");
    }

    #[test]
    fn the_ring_is_bounded() {
        let mut cache = ModelCache::new();
        for i in 0..10 {
            cache.put(model("t1", "page-0", &format!("e{i}")));
        }
        assert_eq!(cache.len_for("t1"), RING_SIZE);
        assert_eq!(cache.current("t1").unwrap().interactive[0].r#ref, "e9");
    }

    #[test]
    fn tabs_are_independent() {
        let mut cache = ModelCache::new();
        cache.put(model("t1", "page-0", "e1"));
        cache.put(model("t2", "page-0", "e1"));
        cache.put(model("t1", "page-0", "e1"));
        assert_eq!(cache.tab_count(), 2);
        // Tab 2's first model is not tab 1's second.
        assert!(cache.diff_base("t2").is_none());
        assert!(cache.diff_base("t1").is_some());
    }

    #[test]
    fn requires_fresh_observation_is_true_with_no_model() {
        let cache = ModelCache::new();
        assert!(cache.requires_fresh_observation("t1", "page-0"));
    }

    #[test]
    fn requires_fresh_observation_is_false_for_the_current_state() {
        let mut cache = ModelCache::new();
        cache.put(model("t1", "page-0", "e1"));
        assert!(!cache.requires_fresh_observation("t1", "page-0"));
    }

    #[test]
    fn requires_fresh_observation_is_true_for_a_stale_state() {
        let mut cache = ModelCache::new();
        cache.put(model("t1", "page-0", "e1"));
        assert!(cache.requires_fresh_observation("t1", "page-9"));
    }

    #[test]
    fn a_truncated_model_demands_a_fresh_perceive() {
        // A truncated model may not contain the ref the caller holds, so trusting
        // it would resolve against a model that never described that element.
        let mut cache = ModelCache::new();
        let mut truncated = model("t1", "page-0", "e1");
        truncated.budget = Budget { truncated: true, ..Budget::default() };
        cache.put(truncated);
        assert!(cache.requires_fresh_observation("t1", "page-0"));
    }

    #[test]
    fn forgetting_a_tab_drops_its_ring_only() {
        let mut cache = ModelCache::new();
        cache.put(model("t1", "page-0", "e1"));
        cache.put(model("t2", "page-0", "e1"));
        cache.forget("t1");
        assert!(cache.current("t1").is_none());
        assert!(cache.current("t2").is_some());
        cache.clear();
        assert_eq!(cache.tab_count(), 0);
    }

    #[test]
    fn an_unknown_tab_has_no_current_and_no_base() {
        let cache = ModelCache::new();
        assert!(cache.current("nope").is_none());
        assert!(cache.previous("nope").is_none());
        assert!(cache.diff_base("nope").is_none());
        assert_eq!(cache.len_for("nope"), 0);
    }
}
