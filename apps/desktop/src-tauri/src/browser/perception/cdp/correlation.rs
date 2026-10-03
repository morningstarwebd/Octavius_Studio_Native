//! The narrow AX/DOM join.
//!
//! One job, deliberately: given a `PageElement`, find the document node it
//! corresponds to. It does not decide semantics (that was [`super::ax`]) and it
//! does not decide position (that is [`super::geometry`]).
//!
//! # Why the join key is not exposed
//!
//! The chain is
//!
//! ```text
//! PageElement.ref -> AxNode.nodeId -> backendNodeId -> DomNode
//! ```
//!
//! and only the first of those is agent-facing. A ref is the *only* addressing
//! the protocol has, so resolution is strict: a ref the model does not contain
//! resolves to nothing. If this layer accepted an invented ref, the agent could
//! name a target that was never perceived and we would actuate a guess.

use std::collections::HashMap;

use super::ax::Candidate;
use super::dom::DomDocument;

/// Where one model element lives, right now, in CDP terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrelatedElement {
    /// The model-facing ref. Nothing downstream should need this.
    pub r#ref: String,
    pub backend_node_id: Option<u64>,
    pub dom_node_id: Option<u64>,
    /// `None` for the main frame; otherwise the `<iframe>`'s frame id.
    pub frame_id: Option<String>,
}

/// A per-observation resolution table.
#[derive(Debug, Clone, Default)]
pub struct Correlation {
    by_ref: HashMap<String, CorrelatedElement>,
}

impl Correlation {
    /// Resolve a model ref to its document node. `None` for a ref that was
    /// never perceived.
    pub fn resolve(&self, r#ref: &str) -> Option<&CorrelatedElement> {
        self.by_ref.get(r#ref)
    }

    pub fn len(&self) -> usize {
        self.by_ref.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_ref.is_empty()
    }

    /// Refs in the model that could not be tied to a DOM node. These are still
    /// actionable via AX alone, but they are the ones worth watching: a page
    /// built entirely from canvas or shadow DOM will produce a lot of them.
    pub fn unresolved(&self) -> Vec<&str> {
        self.by_ref
            .values()
            .filter(|e| e.dom_node_id.is_none())
            .map(|e| e.r#ref.as_str())
            .collect()
    }
}

/// Join the model's elements to DOM nodes.
///
/// `candidates` is the translator's own record of which AX node each ref came
/// from; passing the elements alone would lose that link, because the model
/// deliberately does not carry `backendNodeId`.
pub fn correlate(
    elements: &[crate::browser::perception::model::PageElement],
    candidates: &[Candidate],
    ax: &super::ax_extract::AxTree,
    dom: &DomDocument,
) -> Correlation {
    let mut by_ref: HashMap<String, CorrelatedElement> = HashMap::new();

    for element in elements {
        // Only refs the model actually contains are resolvable. This is the
        // guard that stops an invented ref from reaching the input layer.
        let Some(candidate) = candidates
            .iter()
            .find(|c| format!("e{}", c.element_slot + 1) == element.r#ref)
        else {
            continue;
        };
        let Some(node) = ax.nodes.get(candidate.node_index) else {
            continue;
        };

        let backend_node_id = node.backend_node_id.as_ref().and_then(|b| b.parse().ok());
        let dom_node = backend_node_id.and_then(|b| dom.by_backend_node_id(b));

        by_ref.insert(
            element.r#ref.clone(),
            CorrelatedElement {
                r#ref: element.r#ref.clone(),
                backend_node_id,
                dom_node_id: dom_node.map(|n| n.node_id),
                frame_id: dom_node
                    .and_then(|n| n.frame_id.clone())
                    .or_else(|| backend_node_id.and_then(|b| dom.frame_of(b).map(str::to_string))),
            },
        );
    }

    Correlation { by_ref }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::cdp::ax::{translate, TranslateOptions};
    use crate::browser::perception::model::PageElement;
    use crate::browser::perception::cdp::ax_extract::parse_ax_tree;
    use crate::browser::perception::cdp::dom::parse_document;

    fn setup(ax_json: &str, dom_json: &str) -> (Vec<crate::browser::perception::model::PageElement>, Correlation) {
        let ax = parse_ax_tree(ax_json).unwrap();
        let dom = parse_document(dom_json).unwrap();
        let hints = dom.hints();
        let translation = translate(
            &ax,
            &TranslateOptions {
                dom_hints: hints,
                ..Default::default()
            },
        );
        let correlation = correlate(
            &translation.interactive,
            &translation.candidates,
            &ax,
            &dom,
        );
        (translation.interactive, correlation)
    }

    #[test]
    fn joins_an_element_to_its_dom_node() {
        let (elements, correlation) = setup(
            r##"{"nodes":[{"nodeId":"1","role":"button","name":"Go","backendDOMNodeId":20}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":20,"backendNodeId":20,"nodeType":1,"nodeName":"BUTTON"}]}}"##,
        );
        assert_eq!(elements.len(), 1);
        let resolved = correlation.resolve("e1").expect("resolved");
        assert_eq!(resolved.backend_node_id, Some(20));
        assert_eq!(resolved.dom_node_id, Some(20));
        assert_eq!(resolved.frame_id, None);
    }

    /// The agent may only name something it was actually shown.
    #[test]
    fn an_invented_ref_resolves_to_nothing() {
        let (_, correlation) = setup(
            r##"{"nodes":[{"nodeId":"1","role":"button","name":"Go","backendDOMNodeId":20}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":20,"backendNodeId":20,"nodeType":1,"nodeName":"BUTTON"}]}}"##,
        );
        assert!(correlation.resolve("e1").is_some());
        assert!(correlation.resolve("e99").is_none());
        assert!(correlation.resolve("").is_none());
        assert!(correlation.resolve("E1").is_none(), "refs are case sensitive");
    }

    /// AX-only elements are still actionable, but they are reported so a page
    /// that never joins to the DOM is visible rather than silent.
    #[test]
    fn elements_without_a_dom_node_are_listed_as_unresolved() {
        let (_, correlation) = setup(
            r##"{"nodes":[{"nodeId":"1","role":"button","name":"Go","backendDOMNodeId":999}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":20,"backendNodeId":20,"nodeType":1,"nodeName":"BUTTON"}]}}"##,
        );
        let resolved = correlation.resolve("e1").expect("still resolved via AX");
        assert_eq!(resolved.dom_node_id, None);
        assert_eq!(resolved.backend_node_id, Some(999));
        assert_eq!(correlation.unresolved(), vec!["e1"]);
    }

    #[test]
    fn ax_nodes_without_a_backend_id_still_resolve() {
        let (_, correlation) = setup(
            r##"{"nodes":[{"nodeId":"1","role":"button","name":"Go"}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document"}}"##,
        );
        let resolved = correlation.resolve("e1").unwrap();
        assert_eq!(resolved.backend_node_id, None);
        assert_eq!(resolved.dom_node_id, None);
    }

    #[test]
    fn frame_identity_survives_the_join() {
        let (_, correlation) = setup(
            r##"{"nodes":[{"nodeId":"1","role":"textbox","name":"Card number","backendDOMNodeId":50}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":3,"nodeType":1,"nodeName":"IFRAME",
                  "contentDocument":{"nodeId":4,"nodeType":9,"nodeName":"#document","frameId":"F-9",
                    "children":[{"nodeId":50,"backendNodeId":50,"nodeType":1,"nodeName":"INPUT"}]}}]}}"##,
        );
        assert_eq!(correlation.resolve("e1").unwrap().frame_id.as_deref(), Some("F-9"));
    }

    #[test]
    fn every_model_ref_gets_an_entry() {
        let (elements, correlation) = setup(
            r##"{"nodes":[
                 {"nodeId":"1","role":"button","name":"A","backendDOMNodeId":10},
                 {"nodeId":"2","role":"button","name":"B","backendDOMNodeId":11},
                 {"nodeId":"3","role":"link","name":"C","backendDOMNodeId":12}]}"##,
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":10,"backendNodeId":10,"nodeType":1,"nodeName":"BUTTON"},
                 {"nodeId":11,"backendNodeId":11,"nodeType":1,"nodeName":"BUTTON"},
                 {"nodeId":12,"backendNodeId":12,"nodeType":1,"nodeName":"A"}]}}"##,
        );
        assert_eq!(elements.len(), 3);
        assert_eq!(correlation.len(), 3);
        assert!(correlation.unresolved().is_empty());
    }
}