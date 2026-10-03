//! Composition root: raw CDP payloads in, one production `PageModel` out.
//!
//! ```text
//! getFullAXTree ─▶ ax_extract ─▶ ax ─┐
//! getDocument   ─▶ dom ───────────────┼─▶ correlation ─▶ PageModel v2 ─▶ cache / policy
//! location/history/readyState ─▶ navigation ─┘        geometry (on demand)
//! ```
//!
//! Nothing above this line knows about `PageModel`, and nothing below it parses
//! CDP. That is the whole reason the pieces can be tested apart.
//!
//! Geometry is intentionally absent from the emitted model. See
//! [`super::geometry`].

use std::collections::HashMap;

use crate::browser::perception::cache::ModelCache;
use crate::browser::perception::model::{
    Budget, ElementChange, Navigation, Owner, Ownership, PageDiff, PageModel, PageRef,
    SessionRef, TabRef, Trust,
};

use super::ax::{translate, TranslateOptions};
use super::ax_extract::parse_ax_tree;
use super::correlation::{correlate, Correlation};
use super::dom::{parse_document, DomDocument};
use super::geometry::Viewport;
use super::navigation::{
    classify_page_type, detect_auth, origin_of, relevant_text, scroll_model, state_id,
};

/// Everything one observation needs, gathered before parsing.
#[derive(Debug, Clone)]
pub struct RawObservation {
    // Raw CDP payloads.
    pub ax_tree: String,
    pub dom_document: String,

    // Page state.
    pub url: String,
    pub title: String,
    /// `document.readyState`.
    pub ready_state: String,
    pub viewport: Viewport,

    // Surface identity.
    pub session_id: String,
    pub surface_id: String,
    pub tab_index: u32,
    pub tab_total: u32,
    pub can_go_back: bool,
    pub can_go_forward: bool,

    // Control.
    pub owner: Owner,
    pub ownership_reason: String,
    pub budget_level: u8,

    // Budgets.
    pub max_elements: usize,
    pub max_entities: usize,
}

impl RawObservation {
    /// A minimal observation, for tests and for a surface whose history is not
    /// yet known.
    pub fn minimal(ax_tree: &str, dom_document: &str, url: &str) -> Self {
        Self {
            ax_tree: ax_tree.to_string(),
            dom_document: dom_document.to_string(),
            url: url.to_string(),
            title: String::new(),
            ready_state: "complete".to_string(),
            viewport: Viewport::default(),
            session_id: "session-1".to_string(),
            surface_id: "surface-1".to_string(),
            tab_index: 0,
            tab_total: 1,
            can_go_back: false,
            can_go_forward: false,
            owner: Owner::Agent,
            ownership_reason: "agent initiated".to_string(),
            budget_level: 1,
            max_elements: super::ax::DEFAULT_MAX_ELEMENTS,
            max_entities: super::ax::DEFAULT_MAX_ENTITIES,
        }
    }
}

/// A model plus the tables that are not part of it.
///
/// Correlation is kept beside the model rather than inside it: it is derived,
/// per-observation, and putting it in the model would invite it into the agent's
/// context where CDP ids must not appear.
#[derive(Debug, Clone)]
pub struct Observation {
    pub model: PageModel,
    pub correlation: Correlation,
    pub dom: DomDocument,
}

impl Observation {
    /// The join table for this observation. Callers must not cache it past the
    /// observation it came from.
    pub fn correlation(&self) -> &Correlation {
        &self.correlation
    }
}

/// Build a `PageModel` from one observation.
pub fn observe(raw: &RawObservation) -> Result<Observation, String> {
    let ax = parse_ax_tree(&raw.ax_tree)?;
    let dom = parse_document(&raw.dom_document)?;

    // The DOM's input types and autocomplete feed credential classification.
    let dom_hints = dom.hints();
    let translation = translate(
        &ax,
        &TranslateOptions {
            max_elements: raw.max_elements,
            max_entities: raw.max_entities,
            include_invisible: false,
            dom_hints,
        },
    );

    let mut interactive = translation.interactive;
    let correlation = correlate(&interactive, &translation.candidates, &ax, &dom);

    // The frame a control lives in is a property of the control, and the agent
    // needs it to reason about cross-frame pages. It comes from correlation,
    // never from CDP directly.
    for element in &mut interactive {
        if let Some(correlated) = correlation.resolve(&element.r#ref) {
            element.frame_id = correlated.frame_id.clone();
        }
    }

    let (page_type, type_confidence) = classify_page_type(&raw.url, &raw.title, &interactive);
    let (auth_state, auth_signals) = detect_auth(&interactive, page_type);
    let loading = raw.ready_state != "complete";

    let model = PageModel {
        session: SessionRef {
            session_id: raw.session_id.clone(),
            surface_id: raw.surface_id.clone(),
        },
        tab: TabRef {
            id: raw.surface_id.clone(),
            index: raw.tab_index,
            total: raw.tab_total,
        },
        page: PageRef {
            state_id: state_id(
                &raw.url,
                loading,
                interactive.len(),
                translation.entities.len(),
            ),
            url: raw.url.clone(),
            origin: origin_of(&raw.url),
            title: raw.title.clone(),
            page_type,
            type_confidence,
            loading,
            lifecycle: raw.ready_state.clone(),
        },
        scroll: scroll_model(&raw.viewport),
        navigation: Navigation {
            can_go_back: raw.can_go_back,
            can_go_forward: raw.can_go_forward,
            url: raw.url.clone(),
        },
        authentication: crate::browser::perception::model::Authentication {
            state: auth_state,
            signals: auth_signals,
        },
        ownership: Ownership {
            owner: raw.owner,
            reason: raw.ownership_reason.clone(),
        },
        interactive,
        entities: translation.entities,
        relationships: translation.relationships,
        relevant_text: relevant_text(&ax),
        diff: None,
        budget: Budget {
            level: raw.budget_level,
            ax_scanned: translation.stats.ax_scanned,
            elements_emitted: translation.stats.elements_emitted,
            entities_emitted: translation.stats.entities_emitted,
            truncated: translation.stats.truncated,
            dropped_elements: translation.stats.dropped_elements,
            dropped_entities: translation.stats.dropped_entities,
        },
        // Anything read off the open web is untrusted by definition. There is no
        // path by which page content earns a higher trust level.
        trust: Trust::UntrustedWebContent,
    };

    Ok(Observation {
        model,
        correlation,
        dom,
    })
}

/// Observe and record, so the next observation can be diffed.
pub fn observe_into_cache(raw: &RawObservation, cache: &mut ModelCache) -> Result<PageModel, String> {
    let previous = cache.current(&raw.surface_id).cloned();
    let mut observation = observe(raw)?;
    observation.model.diff = previous
        .as_ref()
        .and_then(|previous| compute_diff(previous, &observation.model));
    cache.put(observation.model.clone());
    Ok(observation.model)
}

/// Diff two observations.
///
/// `None` when they are the same page state, which is the signal the agent uses
/// to know an action changed nothing.
pub fn compute_diff(previous: &PageModel, current: &PageModel) -> Option<PageDiff> {
    let navigation = previous.page.url != current.page.url;
    let page_type_changed = previous.page.page_type != current.page.page_type;

    let before: HashMap<&str, &crate::browser::perception::model::PageElement> =
        previous
            .interactive
            .iter()
            .map(|e| (e.r#ref.as_str(), e))
            .collect();
    let after: HashMap<&str, &crate::browser::perception::model::PageElement> =
        current
            .interactive
            .iter()
            .map(|e| (e.r#ref.as_str(), e))
            .collect();

    let mut added: Vec<String> = Vec::new();
    let mut changed: Vec<ElementChange> = Vec::new();
    for (r#ref, element) in &after {
        match before.get(r#ref) {
            None => added.push((*r#ref).to_string()),
            Some(old) => {
                let mut fields: Vec<String> = Vec::new();
                if old.name != element.name {
                    fields.push("name".to_string());
                }
                if old.value != element.value {
                    fields.push("value".to_string());
                }
                if old.enabled != element.enabled {
                    fields.push("enabled".to_string());
                }
                if old.visible != element.visible {
                    fields.push("visible".to_string());
                }
                if old.ordinal != element.ordinal {
                    fields.push("ordinal".to_string());
                }
                if !fields.is_empty() {
                    changed.push(ElementChange {
                        r#ref: (*r#ref).to_string(),
                        fields,
                    });
                }
            }
        }
    }
    let removed: Vec<String> = before
        .keys()
        .filter(|r#ref| !after.contains_key(*r#ref))
        .map(|r#ref| (*r#ref).to_string())
        .collect();

    let entities_before: std::collections::HashSet<&str> =
        previous.entities.iter().map(|e| e.id.as_str()).collect();
    let entities_after: std::collections::HashSet<&str> =
        current.entities.iter().map(|e| e.id.as_str()).collect();
    let entities_added: Vec<String> = entities_after
        .difference(&entities_before)
        .map(|id| (*id).to_string())
        .collect();
    let entities_removed: Vec<String> = entities_before
        .difference(&entities_after)
        .map(|id| (*id).to_string())
        .collect();

    let text_changed = previous.relevant_text != current.relevant_text;

    let is_empty = added.is_empty()
        && removed.is_empty()
        && changed.is_empty()
        && !text_changed
        && !navigation
        && !page_type_changed
        && entities_added.is_empty()
        && entities_removed.is_empty();

    if is_empty {
        return None;
    }

    Some(PageDiff {
        added,
        removed,
        changed,
        text_changed,
        navigation,
        page_type_changed,
        entities_added,
        entities_removed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::model::{AuthState, Owner, PageType};

    const DOM: &str = r##"{"root":{"nodeId":1,"backendNodeId":1,"nodeType":9,"nodeName":"#document",
        "children":[{"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"HTML","children":[
          {"nodeId":3,"backendNodeId":3,"nodeType":1,"nodeName":"BODY","children":[
            {"nodeId":4,"backendNodeId":4,"nodeType":1,"nodeName":"INPUT",
             "attributes":["type","password"]},
            {"nodeId":5,"backendNodeId":5,"nodeType":1,"nodeName":"BUTTON"}]}]}]}}"##;

    fn ten_cards() -> String {
        let mut nodes = String::from(r##"{"nodes":[{"nodeId":"root","role":"RootWebArea","name":"Search"}"##);
        for i in 0..10u32 {
            nodes.push_str(&format!(
                r##",{{"nodeId":"c{}","role":"group","name":"Clip {}","parentId":"root"}},
                    {{"nodeId":"b{}","role":"button","name":"Download","backendDOMNodeId":{},"parentId":"c{}"}}"##,
                i + 1,
                i + 1,
                100 + i,
                200 + i,
                i + 1
            ));
        }
        nodes.push_str("]}");
        nodes
    }

    fn cards_dom() -> String {
        // Built structurally rather than by string concatenation: hand-escaped
        // JSON in fixtures is its own source of silent test breakage.
        let buttons: Vec<serde_json::Value> = (0..10u32)
            .map(|index| {
                let id = 200 + index;
                serde_json::json!({
                    "nodeId": id,
                    "backendNodeId": id,
                    "nodeType": 1,
                    "nodeName": "BUTTON"
                })
            })
            .collect();
        serde_json::json!({
            "root": {
                "nodeId": 1,
                "backendNodeId": 1,
                "nodeType": 9,
                "nodeName": "#document",
                "children": [{
                    "nodeId": 2,
                    "backendNodeId": 2,
                    "nodeType": 1,
                    "nodeName": "BODY",
                    "children": buttons
                }]
            }
        })
        .to_string()
    }

    #[test]
    fn produces_a_complete_model() {
        let raw = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/search?q=x");
        let observation = observe(&raw).expect("observes");

        let model = &observation.model;
        assert_eq!(model.page.url, "https://site.com/search?q=x");
        assert_eq!(model.page.origin, "https://site.com");
        assert_eq!(model.page.loading, false);
        assert_eq!(model.page.lifecycle, "complete");
        assert_eq!(model.page.page_type, PageType::SearchResults);
        assert_eq!(model.tab.index, 0);
        assert_eq!(model.session.session_id, "session-1");
        assert_eq!(model.ownership.owner, Owner::Agent);
        assert_eq!(model.trust, Trust::UntrustedWebContent);
        assert_eq!(model.budget.elements_emitted, 10);
        assert_eq!(model.budget.entities_emitted, 10);
        assert!(!model.budget.truncated);
    }

    /// The disambiguation survives all the way to the model.
    #[test]
    fn ten_downloads_reach_the_model_as_ten_entities() {
        let raw = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/search");
        let model = observe(&raw).unwrap().model;

        assert_eq!(model.interactive.len(), 10);
        assert_eq!(model.entities.len(), 10);
        let mut labels: Vec<String> = model.entities.iter().filter_map(|e| e.label.clone()).collect();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), 10);
        assert!(model.relevant_text.is_empty());
    }

    #[test]
    fn credentials_are_filtered_at_the_boundary() {
        let ax = r##"{"nodes":[{"nodeId":"1","role":"textbox","name":"Password",
            "backendDOMNodeId":4,"value":"hunter2"}]}"##;
        let raw = RawObservation::minimal(ax, DOM, "https://site.com/login");
        let model = observe(&raw).unwrap().model;

        assert_eq!(model.authentication.state, AuthState::Required);
        assert!(!model.authentication.signals.is_empty());
        // The DOM says `type=password`; the value must not survive.
        assert_eq!(model.interactive.len(), 1);
        assert_eq!(model.interactive[0].value, None);
        assert!(model.relevant_text.contains("hunter2") == false);
    }

    #[test]
    fn no_cdp_identifier_reaches_the_model() {
        let raw = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/");
        let json = serde_json::to_string(&observe(&raw).unwrap().model).unwrap();
        assert!(!json.contains("backendNodeId"), "leak: {json}");
        assert!(!json.contains("\"nodeId\""), "leak: {json}");
        assert!(!json.contains("100,"), "backend ids leaked: {json}");
    }

    #[test]
    fn every_interactive_ref_resolves_through_correlation() {
        let raw = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/");
        let observation = observe(&raw).unwrap();
        for element in &observation.model.interactive {
            assert!(
                observation.correlation.resolve(&element.r#ref).is_some(),
                "{} did not correlate",
                element.r#ref
            );
        }
    }

    #[test]
    fn frame_identity_reaches_the_model() {
        let ax = r##"{"nodes":[{"nodeId":"1","role":"textbox","name":"Card number","backendDOMNodeId":50}]}"##;
        let dom = r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
            {"nodeId":3,"nodeType":1,"nodeName":"IFRAME",
             "contentDocument":{"nodeId":4,"nodeType":9,"nodeName":"#document","frameId":"F-7",
               "children":[{"nodeId":50,"backendNodeId":50,"nodeType":1,"nodeName":"INPUT"}]}}]}}"##;
        let raw = RawObservation::minimal(ax, dom, "https://site.com/pay");
        let model = observe(&raw).unwrap().model;
        assert_eq!(model.interactive[0].frame_id.as_deref(), Some("F-7"));
    }

    #[test]
    fn scroll_state_is_carried() {
        let mut raw = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/");
        raw.viewport = Viewport { scroll_y: 2900.0, scroll_height: 3000.0, inner_height: 800.0, inner_width: 1200.0 };
        let model = observe(&raw).unwrap().model;
        assert_eq!(model.scroll.y, 2900.0);
        assert!(model.scroll.at_bottom);
    }

    #[test]
    fn truncated_pages_say_so_in_the_budget() {
        let mut raw = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/");
        raw.max_elements = 4;
        let model = observe(&raw).unwrap().model;
        assert_eq!(model.interactive.len(), 4);
        assert!(model.budget.truncated);
        assert_eq!(model.budget.dropped_elements, 6);
        assert_eq!(model.budget.ax_scanned, 21);
    }

    #[test]
    fn geometry_is_absent_from_the_model() {
        let raw = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/");
        let model = observe(&raw).unwrap().model;
        assert!(model.interactive.iter().all(|e| e.bounds.is_none()));
    }

    #[test]
    fn a_malformed_payload_is_an_error_not_a_blank_page() {
        let raw = RawObservation::minimal("not json", DOM, "https://site.com/");
        assert!(observe(&raw).is_err());
    }

    // ---- diffing -------------------------------------------------------

    fn model_with(url: &str, names: &[&str]) -> PageModel {
        let mut raw = RawObservation::minimal(&ten_cards(), &cards_dom(), url);
        raw.title = "T".to_string();
        let mut model = observe(&raw).unwrap().model;
        // Replace the interactive set with a controlled one.
        model.interactive = names
            .iter()
            .enumerate()
            .map(|(i, name)| crate::browser::perception::model::PageElement {
                r#ref: format!("e{}", i + 1),
                role: "button".to_string(),
                name: Some((*name).to_string()),
                value: None,
                credential: crate::browser::perception::model::CredentialClass::None,
                actions: vec!["click".to_string()],
                enabled: true,
                visible: true,
                confidence: crate::browser::perception::model::Confidence::High,
                bounds: None,
                frame_id: None,
                ordinal: Some(i as u32 + 1),
            })
            .collect();
        model.entities.clear();
        model.relevant_text = names.join(" ");
        model
    }

    #[test]
    fn an_unchanged_page_diffs_to_none() {
        let a = model_with("https://site.com/", &["One", "Two"]);
        let b = model_with("https://site.com/", &["One", "Two"]);
        assert!(compute_diff(&a, &b).is_none(), "no diff means nothing changed");
    }

    #[test]
    fn renames_are_reported_as_changed_not_added() {
        let a = model_with("https://site.com/", &["Download", "Two"]);
        let b = model_with("https://site.com/", &["Save", "Two"]);
        let diff = compute_diff(&a, &b).expect("diff");
        assert!(diff.added.is_empty());
        assert!(diff.removed.is_empty());
        assert_eq!(diff.changed.len(), 1);
        assert_eq!(diff.changed[0].r#ref, "e1");
        assert!(diff.changed[0].fields.contains(&"name".to_string()));
    }

    #[test]
    fn additions_and_removals_are_reported() {
        let a = model_with("https://site.com/", &["One"]);
        let b = model_with("https://site.com/", &["One", "Two"]);
        let diff = compute_diff(&a, &b).expect("diff");
        assert_eq!(diff.added, vec!["e2"]);
        assert!(diff.removed.is_empty());
    }

    #[test]
    fn navigation_is_reported() {
        let a = model_with("https://site.com/a", &["One"]);
        let b = model_with("https://site.com/b", &["One"]);
        let diff = compute_diff(&a, &b).expect("diff");
        assert!(diff.navigation);
    }

    // ---- cache integration --------------------------------------------

    #[test]
    fn the_first_observation_has_no_diff() {
        let mut cache = ModelCache::new();
        let raw = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/");
        let model = observe_into_cache(&raw, &mut cache).unwrap();
        assert!(model.diff.is_none());
        assert!(cache.current("surface-1").is_some());
    }

    #[test]
    fn the_second_observation_carries_a_diff() {
        let mut cache = ModelCache::new();
        let first = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/a");
        observe_into_cache(&first, &mut cache).unwrap();

        let second = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/b");
        let model = observe_into_cache(&second, &mut cache).unwrap();
        let diff = model.diff.expect("navigation diff");
        assert!(diff.navigation);
    }

    #[test]
    fn a_moved_page_requires_a_fresh_observation() {
        let mut cache = ModelCache::new();
        let raw = RawObservation::minimal(&ten_cards(), &cards_dom(), "https://site.com/a");
        let model = observe_into_cache(&raw, &mut cache).unwrap();

        assert!(!cache.requires_fresh_observation("surface-1", &model.page.state_id));
        assert!(
            cache.requires_fresh_observation("surface-1", "a-different-state"),
            "a new page state must invalidate the old geometry"
        );
    }
}
