//! Hardened extraction of `Accessibility.getFullAXTree` payloads.
//!
//! This is the first half of the CDP adapter. It knows about AX JSON shape and
//! nothing about [`super::model::PageModel`]; the translation into typed
//! elements lives in `ax.rs`. Keeping the two apart means the parsing bugs the
//! gates found can be pinned by fast unit tests without constructing a whole
//! page.
//!
//! # Why this file looks defensive
//!
//! Every helper here walks values recursively rather than indexing fixed
//! positions. Chrome has shipped several shapes for the same field:
//!
//! - accessible name: `"Go"`, `{"value":"Go"}`, or
//!   `{"sources":[{"value":{"value":"Go"}}]}`
//! - booleans: `{"value":true}` and `{"value":{"value":true}}`
//!
//! A positional parser passed the gates only because the gates happened to
//! produce the flat shape. Real sites produce the nested one, and the failure
//! mode is silent: an element that is really disabled reads as enabled, and the
//! agent clicks a dead control and concludes the page is broken.
//!
//! [`NodeId`] deliberately does **not** carry `backendNodeId` onward. It is
//! retained here as an internal correlation key only, and never enters the
//! agent-facing model - see the note on `PageElement`.

use serde_json::Value;

/// One AX node, flattened to the fields the model needs.
///
/// `backend_node_id` is an internal join key for AX/DOM correlation. It is
/// `pub(crate)` in spirit: adapters may read it, nothing may serialise it into
/// the agent's context.
#[derive(Debug, Clone, PartialEq)]
pub struct AxNode {
    /// CDP `nodeId`. Stable only within one `getFullAXTree` response.
    pub node_id: String,
    /// CDP `backendDOMNodeId`, or `None` when Chrome omits it.
    pub backend_node_id: Option<String>,
    pub role: String,
    pub name: Option<String>,
    pub value: Option<String>,
    /// Absent property means "not stated", which we treat as enabled and
    /// visible. Guessing `disabled` from a missing property would break
    /// ordinary buttons.
    pub enabled: Option<bool>,
    pub visible: Option<bool>,
    pub depth: usize,
    pub parent_node_id: Option<String>,
}

impl AxNode {
    /// Effective enabled state, defaulting to enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled.unwrap_or(true)
    }

    /// Effective visibility, defaulting to visible.
    pub fn is_visible(&self) -> bool {
        self.visible.unwrap_or(true)
    }
}

/// A parsed tree plus the lookups the correlator needs.
#[derive(Debug, Clone, Default)]
pub struct AxTree {
    pub nodes: Vec<AxNode>,
}

impl AxTree {
    pub fn get(&self, node_id: &str) -> Option<&AxNode> {
        self.nodes.iter().find(|n| n.node_id == node_id)
    }

    /// The nearest ancestor carrying an accessible name.
    ///
    /// This is what turns ten identical `Download` buttons into ten
    /// distinguishable controls. Without it the agent is told "there are ten
    /// Download buttons, pick one", which is unactionable.
    pub fn container_label(&self, node_id: &str) -> Option<String> {
        let mut cursor = self.get(node_id)?;
        let mut hops = 0;
        while let Some(parent_id) = cursor.parent_node_id.clone() {
            hops += 1;
            // Bound the walk: a malformed tree could otherwise cycle forever.
            if hops > 32 {
                return None;
            }
            let parent = self.get(&parent_id)?;
            if let Some(name) = parent.name.clone().filter(|n| !n.trim().is_empty()) {
                return Some(name);
            }
            cursor = parent;
        }
        None
    }

    pub fn iter(&self) -> impl Iterator<Item = &AxNode> {
        self.nodes.iter()
    }
}

/// Parse `Accessibility.getFullAXTree` output.
pub fn parse_ax_tree(json: &str) -> Result<AxTree, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| format!("AX tree is not JSON: {e}"))?;
    let raw_nodes = root
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or("AX tree has no `nodes` array")?;

    let mut nodes = Vec::with_capacity(raw_nodes.len());
    for raw in raw_nodes {
        let node_id = str_field(raw, "nodeId").unwrap_or_default();
        if node_id.is_empty() {
            continue;
        }
        let ignored = raw
            .get("ignored")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        nodes.push(AxNode {
            node_id,
            backend_node_id: num_field(raw, "backendDOMNodeId").map(|v| v.to_string()),
            role: role_of(raw),
            // An ignored node's name is stale by definition; Chrome keeps it
            // around and it will happily mislead the agent.
            name: if ignored {
                None
            } else {
                find_string(raw.get("name"))
            },
            value: if ignored {
                None
            } else {
                find_string(raw.get("value"))
            },
            enabled: find_property_bool(raw, "disabled").map(|disabled| !disabled),
            visible: find_property_bool(raw, "hidden").map(|hidden| !hidden),
            depth: 0,
            parent_node_id: str_field(raw, "parentId"),
        });
    }

    assign_depths(&mut nodes);
    Ok(AxTree { nodes })
}

/// Derive depth and drop parent links that point at absent nodes.
///
/// `parentId` is the AX parent. It is *not* an `e{id}` model ref and must never
/// be treated as one; confusing the two was one of the gate failures.
fn assign_depths(nodes: &mut [AxNode]) {
    let ids: std::collections::HashSet<String> =
        nodes.iter().map(|n| n.node_id.clone()).collect();
    for node in nodes.iter_mut() {
        node.parent_node_id = node
            .parent_node_id
            .take()
            .filter(|p| ids.contains(p));
    }

    for index in 0..nodes.len() {
        let mut depth = 0usize;
        let mut cursor = index;
        let mut hops = 0usize;
        loop {
            let Some(parent_id) = nodes[cursor].parent_node_id.clone() else {
                break;
            };
            hops += 1;
            if hops > 64 {
                break;
            }
            // A shared/cyclic parent chain would otherwise spin; treat as root.
            match nodes.iter().position(|n| n.node_id == parent_id) {
                Some(next) if next != cursor => {
                    depth += 1;
                    cursor = next;
                }
                _ => break,
            }
        }
        nodes[index].depth = depth;
    }
}

fn role_of(raw: &Value) -> String {
    // Real Chrome sends the role as an *object*, not a string:
    //   "role": { "type": "role", "value": "button" }
    // Reading it as a string yields nothing for every node on a real page,
    // which silently produces an empty model rather than an error. A plain
    // string is accepted too, because hand-written fixtures and older CDP
    // versions use that form.
    raw.get("role")
        .and_then(|value| find_string(Some(value)))
        .map(|role| role.trim().to_string())
        .filter(|role| !role.is_empty())
        .unwrap_or_else(|| "generic".to_string())
}

fn str_field(raw: &Value, key: &str) -> Option<String> {
    raw.get(key).and_then(Value::as_str).map(str::to_string)
}

fn num_field(raw: &Value, key: &str) -> Option<i64> {
    raw.get(key).and_then(Value::as_i64)
}

/// Find `properties[name == key].value` and read a boolean out of it,
/// tolerating both `{"value":true}` and `{"value":{"value":true}}`.
fn find_property_bool(raw: &Value, key: &str) -> Option<bool> {
    let properties = raw.get("properties")?.as_array()?;
    let wanted = key.to_ascii_lowercase();
    for property in properties {
        let name = property
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name == wanted {
            return find_bool(property.get("value"));
        }
    }
    None
}

/// First non-empty string anywhere beneath `value`.
///
/// Prefers a literal `value` key at each level so that, for
/// `{"sources":[{"value":{"value":"Go"}}]}`, the inner `"Go"` wins rather than
/// whichever key happens to come first in the map.
fn find_string(value: Option<&Value>) -> Option<String> {
    fn walk(value: &Value, depth: usize) -> Option<String> {
        if depth > 16 {
            return None;
        }
        match value {
            Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
            Value::Array(items) => items.iter().find_map(|i| walk(i, depth + 1)),
            Value::Object(map) => match map.get("value") {
                // A present `value` key is authoritative even when it is empty.
                // Falling through to sibling keys would read the payload's
                // `type` ("role", "computedString") as the content.
                Some(inner) => walk(inner, depth + 1),
                None => map.values().find_map(|v| walk(v, depth + 1)),
            },
            _ => None,
        }
    }
    value.and_then(|v| walk(v, 0))
}

/// First boolean anywhere beneath `value`, tolerating the same nesting.
fn find_bool(value: Option<&Value>) -> Option<bool> {
    fn walk(value: &Value, depth: usize) -> Option<bool> {
        if depth > 16 {
            return None;
        }
        match value {
            Value::Bool(b) => Some(*b),
            Value::Array(items) => items.iter().find_map(|i| walk(i, depth + 1)),
            Value::Object(map) => match map.get("value") {
                // A present `value` key is authoritative even when it is empty.
                // Falling through to sibling keys would read the payload's
                // `type` ("role", "computedString") as the content.
                Some(inner) => walk(inner, depth + 1),
                None => map.values().find_map(|v| walk(v, depth + 1)),
            },
            _ => None,
        }
    }
    value.and_then(|v| walk(v, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(json: &str) -> AxTree {
        parse_ax_tree(json).expect("tree parses")
    }

#[test]
    fn reads_a_plain_string_name() {
        let t = tree(r#"{"nodes":[{"nodeId":"1","role":"button","name":"Go"}]}"#);
        assert_eq!(t.nodes[0].name.as_deref(), Some("Go"));
    }

    /// Regression, found by running the production gate against real WebView2.
    ///
    /// Chrome encodes `role` as an object, not a string:
    /// `"role": { "type": "role", "value": "button" }`.
    /// Reading it as a string returned nothing for all 108 nodes of a real
    /// page, every node fell back to "generic", and perception reported an
    /// empty model instead of failing. No hand-written fixture had this shape,
    /// because the fixtures were written from the same wrong assumption.
    #[test]
    fn reads_real_chrome_object_encoded_roles() {
        let t = tree(
            r#"{"nodes":[
                 {"nodeId":"13","backendDOMNodeId":13,"ignored":false,
                  "role":{"type":"role","value":"button"},
                  "name":{"type":"computedString","value":"Download"},
                  "properties":[{"name":"disabled","value":{"type":"boolean","value":true}}]},
                 {"nodeId":"6","backendDOMNodeId":6,
                  "role":{"type":"role","value":"textbox"},
                  "name":{"sources":[{"attribute":"aria-label","type":"attribute"}],
                          "type":"computedString","value":"Password"}},
                 {"nodeId":"1","role":{"type":"internalRole","value":"RootWebArea"}}]}"#,
        );
        assert_eq!(t.get("13").unwrap().role, "button");
        assert_eq!(t.get("6").unwrap().role, "textbox");
        assert_eq!(t.get("1").unwrap().role, "RootWebArea");
        assert_eq!(t.get("13").unwrap().name.as_deref(), Some("Download"));
        assert_eq!(t.get("6").unwrap().name.as_deref(), Some("Password"));
        assert_eq!(t.get("13").unwrap().enabled, Some(false));
    }

    /// A role that is present but empty is not a role.
    #[test]
    fn empty_role_falls_back_to_generic() {
        let t = tree(r#"{"nodes":[{"nodeId":"1","role":{"type":"role","value":"  "}}]}"#);
        assert_eq!(t.nodes[0].role, "generic");
        let t = tree(r#"{"nodes":[{"nodeId":"1"}]}"#);
        assert_eq!(t.nodes[0].role, "generic");
    }

    #[test]
    fn reads_object_wrapped_name() {
        let t = tree(r#"{"nodes":[{"nodeId":"1","role":"button","name":{"value":"Go"}}]}"#);
        assert_eq!(t.nodes[0].name.as_deref(), Some("Go"));
    }

    /// Regression: Chrome nests the name inside `sources`, sometimes twice.
    /// The positional parser returned nothing and the button looked unnamed.
    #[test]
    fn reads_name_nested_in_sources() {
        let t = tree(
            r#"{"nodes":[{"nodeId":"1","role":"button",
                 "name":{"sources":[{"value":{"value":"Download clip"}}]}}]}"#,
        );
        assert_eq!(t.nodes[0].name.as_deref(), Some("Download clip"));
    }

    #[test]
    fn reads_deeply_nested_value() {
        let t = tree(
            r#"{"nodes":[{"nodeId":"1","role":"textbox",
                 "value":{"sources":[{"relatedNodes":[],"value":{"value":"hello"}}]}}]}"#,
        );
        assert_eq!(t.nodes[0].value.as_deref(), Some("hello"));
    }

    /// Regression: `disabled` arrived as `{"value":{"value":true}}`. The flat
    /// read missed it, so a disabled control was reported enabled and the agent
    /// clicked something that could not be clicked.
    #[test]
    fn reads_nested_disabled_property() {
        let t = tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","properties":[
                 {"name":"disabled","value":{"value":{"value":true}}}]}]}"#,
        );
        assert_eq!(t.nodes[0].enabled, Some(false));
        assert!(!t.nodes[0].is_enabled());
    }

    #[test]
    fn reads_flat_disabled_property() {
        let t = tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","properties":[
                 {"name":"disabled","value":{"value":true}}]}]}"#,
        );
        assert_eq!(t.nodes[0].enabled, Some(false));
    }

    /// Absent property must not be read as "disabled" or "hidden".
    #[test]
    fn missing_properties_default_to_enabled_and_visible() {
        let t = tree(r#"{"nodes":[{"nodeId":"1","role":"button"}]}"#);
        assert_eq!(t.nodes[0].enabled, None);
        assert!(t.nodes[0].is_enabled());
        assert!(t.nodes[0].is_visible());
    }

    #[test]
    fn hidden_property_inverts_visibility() {
        let t = tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","properties":[
                 {"name":"hidden","value":{"value":true}}]}]}"#,
        );
        assert_eq!(t.nodes[0].visible, Some(false));
    }

    #[test]
    fn ignored_nodes_do_not_carry_names() {
        let t = tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","ignored":true,"name":"Stale label"}]}"#,
        );
        assert_eq!(t.nodes[0].name, None);
    }

    #[test]
    fn parent_links_resolve_and_depth_follows_them() {
        let t = tree(
            r#"{"nodes":[
                 {"nodeId":"1","role":"RootWebArea","name":"Page"},
                 {"nodeId":"2","role":"group","name":"Card","parentId":"1"},
                 {"nodeId":"3","role":"button","name":"Download","parentId":"2"}]}"#,
        );
        assert_eq!(t.get("3").unwrap().depth, 2);
        assert_eq!(t.get("2").unwrap().depth, 1);
        assert_eq!(t.get("1").unwrap().depth, 0);
    }

    /// Regression: `parentId` is an AX node id, not a model ref. A dangling one
    /// must be dropped rather than kept as a broken link.
    #[test]
    fn dangling_parent_is_dropped() {
        let t = tree(
            r#"{"nodes":[{"nodeId":"2","role":"button","name":"Go","parentId":"999"}]}"#,
        );
        assert_eq!(t.nodes[0].parent_node_id, None);
        assert_eq!(t.nodes[0].depth, 0);
    }

    #[test]
    fn cyclic_parents_terminate() {
        let t = tree(
            r#"{"nodes":[
                 {"nodeId":"1","role":"a","parentId":"2"},
                 {"nodeId":"2","role":"b","parentId":"1"}]}"#,
        );
        assert!(t.nodes.iter().all(|n| n.depth <= 64));
    }

    /// The reason container labelling exists: ten identical buttons become ten
    /// distinguishable controls.
    #[test]
    fn identical_buttons_disambiguate_by_container() {
        let mut nodes = String::from(r#"{"nodes":[{"nodeId":"root","role":"RootWebArea"}"#);
        for i in 0..10u32 {
            let card = i + 1;
            let button = 100 + i;
            nodes.push_str(&format!(
                r#",{{"nodeId":"c{card}","role":"group","name":"Clip {card}","parentId":"root"}},
                    {{"nodeId":"b{button}","role":"button","name":"Download","parentId":"c{card}"}}"#
            ));
        }
        nodes.push_str("]}");
        let t = tree(&nodes);

        let mut labels: Vec<String> = t
            .iter()
            .filter(|n| n.name.as_deref() == Some("Download"))
            .map(|n| t.container_label(&n.node_id).unwrap_or_default())
            .collect();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), 10, "each Download button needs its own card label");
        assert_eq!(labels[0], "Clip 1");
    }

    #[test]
    fn container_label_skips_unnamed_ancestors() {
        let t = tree(
            r#"{"nodes":[
                 {"nodeId":"1","role":"RootWebArea","name":"Page"},
                 {"nodeId":"2","role":"generic","parentId":"1"},
                 {"nodeId":"3","role":"group","name":"Alpine Drone 4K","parentId":"2"},
                 {"nodeId":"4","role":"button","name":"Download","parentId":"3"}]}"#,
        );
        assert_eq!(
            t.container_label("4").as_deref(),
            Some("Alpine Drone 4K"),
            "should walk past the unnamed generic node"
        );
    }

    #[test]
    fn backend_node_id_is_retained_for_correlation_only() {
        let t = tree(r#"{"nodes":[{"nodeId":"1","role":"button","backendDOMNodeId":77}]}"#);
        assert_eq!(t.nodes[0].backend_node_id.as_deref(), Some("77"));
    }

    #[test]
    fn rejects_payload_without_nodes() {
        assert!(parse_ax_tree(r#"{"other":true}"#).is_err());
    }

    #[test]
    fn rejects_non_json() {
        assert!(parse_ax_tree("not json").is_err());
    }
}