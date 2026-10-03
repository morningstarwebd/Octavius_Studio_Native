//! DOM structure from `DOM.getDocument`, and the per-element facts the AX
//! layer cannot supply.
//!
//! AX answers *what an element is*. The DOM answers *which document node it
//! corresponds to*, and it is also the only reliable source for input type and
//! autocomplete - Chrome's AX tree does not mark password fields, so a
//! password box is indistinguishable from a search box until this layer says
//! otherwise.
//!
//! # Shape notes
//!
//! - `nodeId` arrives as a JSON **number**, not a string. Reading it as a
//!   string silently yields nothing.
//! - `attributes` is a flat alternating array: `["type","password","id","pw"]`.
//!   Reading it as key/value pairs is a common and quiet failure.
//! - The `#document` root is depth 0 and is *not* a descendant of `<html>`.
//!   Treating depth 0 as "inside the document body" inverts every containment
//!   question asked about it.
//! - An `<iframe>`'s content document is nested underneath the element. It is
//!   a separate document with its own frame id, and flattening it into the main
//!   document would let the agent act on a coordinate belonging to another
//!   frame.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use super::ax::DomHint;

/// CDP node types we distinguish.
pub const ELEMENT_NODE: u8 = 1;
pub const DOCUMENT_NODE: u8 = 9;

/// One DOM node, flattened.
#[derive(Debug, Clone, PartialEq)]
pub struct DomNode {
    pub node_id: u64,
    pub backend_node_id: Option<u64>,
    pub node_type: u8,
    /// Uppercased for elements (`DIV`), verbatim otherwise (`#document`).
    pub node_name: String,
    pub attributes: BTreeMap<String, String>,
    /// Present on the content document of an `<iframe>`.
    pub frame_id: Option<String>,
    /// 0 for the `#document` root; 1 for `<html>`; and so on.
    pub depth: usize,
    pub parent_node_id: Option<u64>,
    /// `childNodeCount` as CDP reported it.
    ///
    /// This is how a truncated tree is detectable. A node that declares more
    /// children than were delivered is proof the response was cut short, which
    /// is otherwise indistinguishable from a small page.
    pub declared_children: usize,
}

impl DomNode {
    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes.get(key).map(String::as_str)
    }

    pub fn is_element(&self) -> bool {
        self.node_type == ELEMENT_NODE
    }
}

/// A parsed document plus its indexes.
#[derive(Debug, Clone, Default)]
pub struct DomDocument {
    pub nodes: Vec<DomNode>,
    by_node_id: HashMap<u64, usize>,
    by_backend: HashMap<u64, usize>,
    /// True when some node declared more children than the response delivered.
    ///
    /// Measured, because it is otherwise invisible: `DOM.getDocument` with
    /// default parameters returns a shallow tree (4 nodes where the full tree
    /// had 12), and a truncated tree is indistinguishable from a small page. The
    /// symptom is correlation quietly resolving nothing.
    pub truncated: bool,
}

impl DomDocument {
    pub fn get(&self, node_id: u64) -> Option<&DomNode> {
        self.by_node_id.get(&node_id).map(|i| &self.nodes[*i])
    }

    pub fn by_backend_node_id(&self, backend_node_id: u64) -> Option<&DomNode> {
        self.by_backend.get(&backend_node_id).map(|i| &self.nodes[*i])
    }

    /// The frame a node belongs to, if any. `None` means the main frame.
    pub fn frame_of(&self, backend_node_id: u64) -> Option<&str> {
        self.by_backend
            .get(&backend_node_id)
            .and_then(|i| self.nodes[*i].frame_id.as_deref())
    }

    /// Input type, defaulting to `text` when the attribute is absent - which is
    /// what the HTML spec says, and what Chrome assumes.
    fn input_type_of(node: &DomNode) -> String {
        node.attribute("type")
            .unwrap_or("text")
            .trim()
            .to_ascii_lowercase()
    }

    /// Build the classification hint for one node.
    pub fn hint(&self, backend_node_id: u64) -> Option<DomHint> {
        let node = self.by_backend_node_id(backend_node_id)?;
        if !node.is_element() {
            return None;
        }
        let is_input = node.node_name.eq_ignore_ascii_case("input")
            || node.node_name.eq_ignore_ascii_case("textarea");
        Some(DomHint {
            tag: Some(node.node_name.clone()),
            // Only form controls carry an input type. Reporting `text` for a
            // `<div>` would let the name-based heuristics be overridden by a
            // type the element does not have.
            input_type: is_input.then(|| Self::input_type_of(node)),
            autocomplete: node.attribute("autocomplete").map(str::to_string),
            label_hint: node
                .attribute("aria-label")
                .or_else(|| node.attribute("placeholder"))
                .or_else(|| node.attribute("name"))
                .map(str::to_string),
        })
    }

    /// Every hint, keyed by `backendNodeId` as a string, ready for
    /// [`super::ax::TranslateOptions`].
    pub fn hints(&self) -> HashMap<String, DomHint> {
        self.nodes
            .iter()
            .filter(|n| n.is_element())
            .filter_map(|node| {
                let backend = node.backend_node_id?;
                self.hint(backend).map(|hint| (backend.to_string(), hint))
            })
            .collect()
    }

    /// Total number of frames, including the main frame. Used to sanity-check
    /// that nested documents were captured rather than dropped.
    pub fn frame_count(&self) -> usize {
        1 + self
            .nodes
            .iter()
            .filter(|n| n.node_type == DOCUMENT_NODE && n.frame_id.is_some())
            .count()
    }
}

/// Parse a `DOM.getDocument` response.
pub fn parse_document(json: &str) -> Result<DomDocument, String> {
    let value: Value = serde_json::from_str(json).map_err(|e| format!("DOM document is not JSON: {e}"))?;
    let root = value
        .get("root")
        .ok_or("DOM document has no `root`")?;

    let mut document = DomDocument::default();
    // The #document root is depth 0 and has no parent.
    walk(root, None, 0, None, &mut document);
    document.reindex();
    Ok(document)
}

fn walk(
    raw: &Value,
    parent_node_id: Option<u64>,
    depth: usize,
    frame_id: Option<String>,
    document: &mut DomDocument,
) {
    let Some(node_id) = number(raw.get("nodeId")) else {
        return;
    };

    // An element's frame is the frame it lives in; the content document
    // introduces its own.
    let node_name = raw
        .get("nodeName")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let node_type = number(raw.get("nodeType")).unwrap_or(0) as u8;
    let own_frame = if node_type == DOCUMENT_NODE {
        frame_id.clone()
    } else {
        frame_id.clone()
    };

    let declared = number(raw.get("childNodeCount")).unwrap_or(0) as usize;
    let delivered = raw
        .get("children")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0)
        + usize::from(raw.get("contentDocument").is_some());
    if declared > delivered {
        // A node promised children it did not send. Record it rather than
        // inferring a small page.
        document.truncated = true;
    }

    document.nodes.push(DomNode {
        node_id,
        backend_node_id: number(raw.get("backendNodeId")),
        node_type,
        node_name: if node_type == ELEMENT_NODE {
            node_name.to_ascii_uppercase()
        } else {
            node_name
        },
        attributes: parse_attributes(raw.get("attributes")),
        frame_id: own_frame,
        depth,
        parent_node_id,
        declared_children: declared,
    });

    // `contentDocument` is how an iframe's inner document is delivered.
    let child_frame = raw
        .get("contentDocument")
        .and_then(|d| d.get("frameId"))
        .and_then(Value::as_str)
        .map(str::to_string);
    if let Some(content) = raw.get("contentDocument") {
        walk(content, Some(node_id), depth + 1, child_frame, document);
    }

    if let Some(children) = raw.get("children").and_then(Value::as_array) {
        for child in children {
            walk(child, Some(node_id), depth + 1, frame_id.clone(), document);
        }
    }
}

/// Read CDP's flat alternating attribute array.
///
/// An odd-length array (which happens on truncated payloads) yields the pairs
/// that are complete and drops the dangling key rather than inventing a value.
fn parse_attributes(raw: Option<&Value>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Some(items) = raw.and_then(Value::as_array) else {
        return map;
    };
    let mut index = 0;
    while index + 1 < items.len() {
        let (Some(key), Some(value)) = (
            items[index].as_str(),
            items[index + 1].as_str(),
        ) else {
            index += 2;
            continue;
        };
        map.insert(key.to_ascii_lowercase(), value.to_string());
        index += 2;
    }
    map
}

/// `nodeId` is a JSON number. Accepting a string form too keeps hand-written
/// fixtures and future CDP versions from failing silently.
fn number(raw: Option<&Value>) -> Option<u64> {
    match raw? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

impl DomDocument {
    fn reindex(&mut self) {
        self.by_node_id.clear();
        self.by_backend.clear();
        for (index, node) in self.nodes.iter().enumerate() {
            self.by_node_id.insert(node.node_id, index);
            if let Some(backend) = node.backend_node_id {
                self.by_backend.entry(backend).or_insert(index);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_minimal_document() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"backendNodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"HTML"}]}}"##,
        )
        .expect("parses");
        assert_eq!(document.nodes.len(), 2);
        assert_eq!(document.nodes[0].depth, 0);
        assert_eq!(document.nodes[0].node_name, "#document");
        assert_eq!(document.nodes[1].node_name, "HTML");
        assert_eq!(document.nodes[1].parent_node_id, Some(1));
    }

    /// Regression: `nodeId` is a number. A string read produced an empty
    /// document and every downstream stage saw an empty page.
    #[test]
    fn numeric_node_ids_are_accepted() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"backendNodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":42,"backendNodeId":42,"nodeType":1,"nodeName":"BODY"}]}}"##,
        )
        .unwrap();
        assert!(document.get(42).is_some());
        assert!(document.by_backend_node_id(42).is_some());
    }

    #[test]
    fn string_node_ids_are_tolerated() {
        let document = parse_document(
            r##"{"root":{"nodeId":"1","nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":"7","nodeType":1,"nodeName":"BODY"}]}}"##,
        )
        .unwrap();
        assert!(document.get(7).is_some());
    }

    /// Regression: attributes are flat `[name, value, name, value]`.
    #[test]
    fn attributes_are_paired_not_indexed() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"INPUT",
                   "attributes":["type","password","name","pw","autocomplete","current-password"]}]}}"##,
        )
        .unwrap();
        let node = document.by_backend_node_id(2).unwrap();
        assert_eq!(node.attribute("type"), Some("password"));
        assert_eq!(node.attribute("name"), Some("pw"));
        assert_eq!(node.attribute("autocomplete"), Some("current-password"));
        assert_eq!(node.attribute("id"), None);
    }

    #[test]
    fn odd_length_attributes_drop_the_dangling_key() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":2,"nodeType":1,"nodeName":"INPUT",
                   "attributes":["type","password","name"]}]}}"##,
        )
        .unwrap();
        let node = document.get(2).unwrap();
        assert_eq!(node.attribute("type"), Some("password"));
        assert_eq!(node.attribute("name"), None);
    }

    /// Regression: the `#document` root is depth 0, and it is not inside the
    /// HTML element. Depth 0 must never be read as "in the body".
    #[test]
    fn document_root_is_depth_zero_and_not_a_descendant_of_html() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":2,"nodeType":1,"nodeName":"HTML","children":[
                   {"nodeId":3,"nodeType":1,"nodeName":"BODY"}]}]}}"##,
        )
        .unwrap();
        let root = document.get(1).unwrap();
        assert_eq!(root.depth, 0);
        assert_eq!(root.parent_node_id, None);
        let html = document.get(2).unwrap();
        assert_eq!(html.depth, 1);
        assert_eq!(html.parent_node_id, Some(1));
        assert_eq!(document.get(3).unwrap().depth, 2);
    }

    #[test]
    fn input_type_defaults_to_text() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"INPUT"}]}}"##,
        )
        .unwrap();
        assert_eq!(document.hint(2).unwrap().input_type.as_deref(), Some("text"));
    }

    #[test]
    fn non_inputs_report_no_input_type() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"DIV"}]}}"##,
        )
        .unwrap();
        let hint = document.hint(2).unwrap();
        assert_eq!(hint.tag.as_deref(), Some("DIV"));
        assert_eq!(
            hint.input_type, None,
            "a div must not claim to be a text input"
        );
    }

    #[test]
    fn password_inputs_are_detected() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"INPUT",
                   "attributes":["type","password"]}]}}"##,
        )
        .unwrap();
        assert_eq!(
            document.hint(2).unwrap().input_type.as_deref(),
            Some("password")
        );
    }

    #[test]
    fn label_hints_come_from_aria_then_placeholder_then_name() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                   {"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"INPUT",
                    "attributes":["aria-label","From ARIA","placeholder","From placeholder"]},
                   {"nodeId":3,"backendNodeId":3,"nodeType":1,"nodeName":"INPUT",
                    "attributes":["placeholder","From placeholder"]},
                   {"nodeId":4,"backendNodeId":4,"nodeType":1,"nodeName":"INPUT",
                    "attributes":["name","from-name"]}]}}"##,
        )
        .unwrap();
        assert_eq!(document.hint(2).unwrap().label_hint.as_deref(), Some("From ARIA"));
        assert_eq!(
            document.hint(3).unwrap().label_hint.as_deref(),
            Some("From placeholder")
        );
        assert_eq!(document.hint(4).unwrap().label_hint.as_deref(), Some("from-name"));
    }

    /// Regression: iframe content must keep its own frame identity and its own
    /// depth chain, not be flattened into the parent document.
    #[test]
    fn iframe_content_keeps_its_own_frame_and_depth() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":2,"nodeType":1,"nodeName":"HTML","children":[
                   {"nodeId":3,"nodeType":1,"nodeName":"IFRAME",
                    "contentDocument":{"nodeId":4,"nodeType":9,"nodeName":"#document","frameId":"F-1",
                      "children":[{"nodeId":5,"nodeType":1,"nodeName":"INPUT","backendNodeId":50}]}}]}]}}"##,
        )
        .unwrap();
        let inner_document = document.get(4).unwrap();
        assert_eq!(inner_document.node_type, DOCUMENT_NODE);
        assert_eq!(inner_document.frame_id.as_deref(), Some("F-1"));
        assert!(inner_document.depth > document.get(3).unwrap().depth);

        let inner_input = document.by_backend_node_id(50).unwrap();
        assert_eq!(inner_input.frame_id.as_deref(), Some("F-1"));
        assert_eq!(document.frame_of(50), Some("F-1"));
        assert_eq!(document.frame_count(), 2);
    }

    #[test]
    fn main_frame_nodes_have_no_frame_id() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"INPUT"}]}}"##,
        )
        .unwrap();
        assert_eq!(document.frame_of(2), None);
        assert_eq!(document.frame_count(), 1);
    }

    #[test]
    fn hints_are_keyed_for_the_translator() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"nodeType":9,"nodeName":"#document","children":[
                 {"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"INPUT",
                  "attributes":["type","password"]},
                 {"nodeId":3,"nodeType":3,"nodeName":"#text"}]}}"##,
        )
        .unwrap();
        let hints = document.hints();
        assert_eq!(hints.len(), 1, "text nodes get no hint");
        assert_eq!(hints.get("2").unwrap().input_type.as_deref(), Some("password"));
    }

#[test]
    fn rejects_a_payload_without_a_root() {
        assert!(parse_document(r#"{"nodes":[]}"#).is_err());
        assert!(parse_document("not json").is_err());
    }

    /// Regression, measured against real WebView2.
    ///
    /// `DOM.getDocument` with default parameters returned 4 nodes where the
    /// full tree had 12. Nothing errored; correlation simply resolved nothing.
    /// The declared child counts are the only evidence that data was missing.
    #[test]
    fn a_shallow_tree_is_flagged_as_truncated() {
        let shallow = parse_document(
            r##"{"root":{"nodeId":1,"backendNodeId":1,"nodeType":9,"nodeName":"#document",
                 "childNodeCount":1,"children":[
                   {"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"HTML",
                    "childNodeCount":3,"children":[
                      {"nodeId":3,"backendNodeId":3,"nodeType":1,"nodeName":"HEAD","childNodeCount":0}]}]}}"##,
        )
        .unwrap();
        assert!(shallow.truncated, "HTML declared 3 children but sent 1");
        assert_eq!(shallow.nodes.len(), 3, "root, html and the one delivered child");
    }

    #[test]
    fn a_complete_tree_is_not_flagged() {
        let full = parse_document(
            r##"{"root":{"nodeId":1,"backendNodeId":1,"nodeType":9,"nodeName":"#document",
                 "childNodeCount":1,"children":[
                   {"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"HTML","childNodeCount":1,"children":[
                     {"nodeId":3,"backendNodeId":3,"nodeType":1,"nodeName":"BODY","childNodeCount":0}]}]}}"##,
        )
        .unwrap();
        assert!(!full.truncated);
        assert_eq!(full.nodes.len(), 3);
    }

    #[test]
    fn a_missing_child_count_is_not_treated_as_truncation() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"backendNodeId":1,"nodeType":9,"nodeName":"#document",
                 "children":[{"nodeId":2,"backendNodeId":2,"nodeType":1,"nodeName":"BODY"}]}}"##,
        )
        .unwrap();
        assert!(!document.truncated, "absent counts must not invent truncation");
    }

    /// Confirmed against live WebView2: the AX `backendDOMNodeId` and the DOM
    /// `backendNodeId` are the same space, which is what makes the join possible.
    #[test]
    fn ax_backend_ids_index_the_same_space_as_dom_backend_ids() {
        let document = parse_document(
            r##"{"root":{"nodeId":1,"backendNodeId":1,"nodeType":9,"nodeName":"#document",
                 "childNodeCount":1,"children":[
                   {"nodeId":18,"backendNodeId":12,"nodeType":1,"nodeName":"BUTTON",
                    "attributes":["id","go"],"childNodeCount":0}]}}"##,
        )
        .unwrap();
        let node = document.by_backend_node_id(12).expect("AX id 12 resolves");
        assert_eq!(node.node_name, "BUTTON");
        assert_eq!(node.node_id, 18);
        assert_eq!(node.attribute("id"), Some("go"));
    }
}
