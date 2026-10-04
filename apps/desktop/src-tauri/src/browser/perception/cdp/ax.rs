//! Translation from hardened [`ax_extract::AxNode`] records into the production
//! `PageModel` types.
//!
//! This layer is deliberately *not* a second parser. All the CDP-shaped
//! unpleasantness was already absorbed by [`super::ax_extract`]; what remains
//! here is semantic: which AX nodes are actionable, what they are called, what
//! they may act on, which are credentials, and how they group into entities.
//!
//! # The id boundary
//!
//! `backendNodeId` stops at [`super::ax_extract`]. Nothing in this file reads
//! it, and [`PageElement`] has no field that could hold it, so the leak the
//! architecture forbids is a compile error rather than a review finding. Model
//! identity is the `PageRef` assigned here, which is stable only within one
//! observation - freshness across observations is [`super::cache`]'s job.
//!
//! # Geometry is absent on purpose
//!
//! `bounds` is left `None`. Semantics decide *what* to act on; geometry tells
//! the action layer *where* it is, and must be resolved immediately before
//! actuation so a scroll or navigation cannot make a stored rectangle lie.
//! Populating bounds belongs to `geometry.rs`, after DOM correlation.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value;

use super::ax_extract::{AxNode, AxTree};
use super::super::model::{
    Bounds, Confidence, CredentialClass, MediaField, PageElement, PageEntity, Relationship,
};

/// Largest number of interactive elements emitted for one observation.
///
/// Perception runs on every navigation, so an unbounded tree on a large page
/// would blow the model's context budget. Truncation is recorded rather than
/// silent, so the agent can tell "not on the page" from "past the cap".
pub const DEFAULT_MAX_ELEMENTS: usize = 400;

/// Largest number of entities emitted for one observation.
pub const DEFAULT_MAX_ENTITIES: usize = 120;

/// A DOM fact that AX cannot supply on its own.
///
/// Chrome's AX tree does **not** reliably mark password fields, so
/// classification from semantics alone would let a password box through as an
/// ordinary textbox. The DOM correlation layer supplies these instead.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DomHint {
    pub tag: Option<String>,
    pub input_type: Option<String>,
    pub autocomplete: Option<String>,
    /// Accessible name from `aria-label` / `placeholder`, used only as a
    /// classification hint and never as the element's name.
    pub label_hint: Option<String>,
}

/// What the translation produced, before navigation and geometry fill the rest.
#[derive(Debug, Clone)]
pub struct AxTranslation {
    pub interactive: Vec<PageElement>,
    /// Kept beside the model so [`super::correlation`] can join refs to DOM
    /// nodes without the model carrying a CDP id.
    pub candidates: Vec<Candidate>,
    pub entities: Vec<PageEntity>,
    pub relationships: Vec<Relationship>,
    pub stats: TranslationStats,
}

/// Counters for [`super::model::Budget`], so the agent can see that an
/// observation was capped rather than complete.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TranslationStats {
    pub ax_scanned: u32,
    pub elements_emitted: u32,
    pub entities_emitted: u32,
    pub dropped_elements: u32,
    pub dropped_entities: u32,
    pub truncated: bool,
}

/// Knobs for [`translate`].
#[derive(Debug, Clone)]
pub struct TranslateOptions {
    pub max_elements: usize,
    pub max_entities: usize,
    /// Emit elements the page marks hidden. Off by default: a hidden control is
    /// not something the agent can act on or the user can see.
    pub include_invisible: bool,
    /// Keyed by `backendNodeId`. Only classification reads this.
    pub dom_hints: HashMap<String, DomHint>,
}

impl Default for TranslateOptions {
    fn default() -> Self {
        Self {
            max_elements: DEFAULT_MAX_ELEMENTS,
            max_entities: DEFAULT_MAX_ENTITIES,
            include_invisible: false,
            dom_hints: HashMap::new(),
        }
    }
}

/// What an AX node means, independent of any model type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Affordance {
    Click,
    Type,
    /// An editable combobox: free text *and* a popup choice.
    TypeAndSelect,
    Select,
    Scroll,
    None,
}

/// Map an AX role to what may be done to it.
///
/// An element with no affordance is not emitted at all. Emitting every
/// `text` node would hand the agent a wall of prose with no way to act on it.
fn affordance(role: &str) -> Affordance {
    match role {
        "button" | "link" | "tab" | "menuitem" | "menuitemcheckbox" | "menuitemradio"
        | "checkbox" | "radio" | "switch" | "option" | "treeitem" => Affordance::Click,
        "textbox" | "searchbox" => Affordance::Type,
        // ARIA 1.2 `combobox` is an *editable* text input with a popup attached;
        // `listbox` is the select-only widget. DuckDuckGo's home search field is
        // a combobox, so mapping combobox to select-only meant the one element
        // the research coordinator must click and type into had no `type`
        // affordance, and `research_start` reported `no_search_box` on a page
        // with a perfectly good search box.
        "combobox" => Affordance::TypeAndSelect,
        "listbox" => Affordance::Select,
        "slider" | "spinbutton" => Affordance::Type,
        "scrollbar" => Affordance::Scroll,
        _ => Affordance::None,
    }
}

fn actions_for(affordance: Affordance) -> Vec<String> {
    let mut actions = Vec::new();
    match affordance {
        // A textbox is also clickable, and telling the agent so saves a round
        // trip when the goal is focus rather than text entry.
        Affordance::Type => {
            actions.push("click".to_string());
            actions.push("type".to_string());
        }
        Affordance::TypeAndSelect => {
            actions.push("click".to_string());
            actions.push("type".to_string());
            actions.push("select".to_string());
        }
        Affordance::Select => actions.push("select".to_string()),
        Affordance::Click => actions.push("click".to_string()),
        Affordance::Scroll => actions.push("scroll".to_string()),
        Affordance::None => {}
    }
    actions
}

/// Roles that can act as a container for grouping results.
fn is_container(role: &str) -> bool {
    matches!(
        role,
        "group" | "list" | "listitem" | "article" | "row" | "section" | "figure" | "main"
    )
}

/// Classify a node as a credential sink, most reliable signal first.
///
/// Order matters. DOM facts beat semantics because a field labelled
/// "Search" can still be `type=password`, and a field named "Password" is
/// usually a username field on some sites.
fn classify_credential(node: &AxNode, hint: Option<&DomHint>) -> CredentialClass {
    if let Some(hint) = hint {
        if hint.input_type.as_deref() == Some("password") {
            return CredentialClass::Password;
        }
        match hint.autocomplete.as_deref() {
            Some("one-time-code") | Some("otp") => return CredentialClass::Otp,
            Some("cc-number") => return CredentialClass::Card,
            Some("cc-csc") | Some("cc-cvv") => return CredentialClass::Cvc,
            _ => {}
        }
    }

    let haystack = [
        node.name.as_deref(),
        hint.and_then(|h| h.label_hint.as_deref()),
    ]
    .into_iter()
    .flatten()
    .map(str::to_lowercase)
    .collect::<Vec<_>>()
    .join(" ");

    // Name-based classification only means something for something a person
    // could actually type a secret into. DuckDuckGo's home page ships a
    // marketing button named "A simple, secure password manager"; matching the
    // word "password" in it reported an auth wall on a page with no wall at
    // all, and `research_start` refused to type into a perfectly usable search
    // box. A button, link or heading is never a credential field.
    if !matches!(node.role.as_str(), "textbox" | "searchbox" | "combobox") {
        return CredentialClass::None;
    }

    // One-time codes before passwords: an MFA box is often labelled "Code" or
    // "Verification" and would otherwise be missed entirely.
    if contains_any(
        &haystack,
        &["one-time", "one time", "otp", "2fa", "mfa", "verification code", "auth code", "security code"],
    ) {
        return CredentialClass::Otp;
    }
    if contains_any(&haystack, &["card number", "cardnumber", "debit card", "credit card"]) {
        return CredentialClass::Card;
    }
    if contains_any(&haystack, &["cvc", "cvv", "security code"]) {
        return CredentialClass::Cvc;
    }
    // The DOM's input type is authoritative for *whether* a field is secret. A
    // field the DOM calls `email` is readable no matter what it is labelled, and
    // plenty of login forms label their username field "Password". OTP, card
    // and CVC still classify by name: those are text inputs by design, so the
    // input type says nothing useful about them.
    if hint.and_then(|h| h.input_type.as_deref()).is_some() {
        return CredentialClass::None;
    }
    if contains_any(&haystack, &["password", "passphrase", "passcode"]) {
        return CredentialClass::Password;
    }
    CredentialClass::None
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

/// How much to trust our own reading of this element.
///
/// Low confidence tells the agent to verify rather than assume, which is the
/// difference between a recoverable mistake and a confident wrong click.
fn confidence_for(node: &AxNode, affordance: Affordance) -> Confidence {
    let named = node.name.as_deref().is_some_and(|n| !n.trim().is_empty());
    match (affordance, named, node.is_enabled(), node.is_visible()) {
        (Affordance::None, _, _, _) => Confidence::Low,
        (_, false, _, _) => Confidence::Medium,
        (Affordance::Type, true, true, true) => Confidence::High,
        _ => Confidence::Medium,
    }
}

/// A node selected for emission, before it becomes a `PageElement`.
#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    pub(crate) node_index: usize,
    affordance: Affordance,
    credential: CredentialClass,
    confidence: Confidence,
    /// Index into `translation.interactive`, used to wire entity membership.
    pub(crate) element_slot: usize,
}

/// Translate a parsed AX tree into the model's element and entity views.
pub fn translate(tree: &AxTree, options: &TranslateOptions) -> AxTranslation {
    let mut stats = TranslationStats {
        ax_scanned: tree.nodes.len() as u32,
        ..Default::default()
    };

    // Pass 1: choose the actionable nodes, in document order.
    //
    // Document order matters twice over: it makes refs reproducible for the same
    // page, and it keeps the emitted prefix meaningful when the cap truncates.
    let mut candidates: Vec<Candidate> = Vec::new();
    for (index, node) in tree.iter().enumerate() {
        let affordance = affordance(&node.role);
        if affordance == Affordance::None {
            continue;
        }
        if !node.is_visible() && !options.include_invisible {
            continue;
        }
        let hint = node
            .backend_node_id
            .as_ref()
            .and_then(|id| options.dom_hints.get(id));

        candidates.push(Candidate {
            node_index: index,
            affordance,
            credential: classify_credential(node, hint),
            confidence: confidence_for(node, affordance),
            element_slot: 0,
        });
        if candidates.len() >= options.max_elements {
            break;
        }
    }
    stats.dropped_elements = tree
        .iter()
        .filter(|n| affordance(&n.role) != Affordance::None && n.is_visible())
        .count()
        .saturating_sub(candidates.len()) as u32;

    // Pass 2: materialise elements. Refs are assigned here, sequentially.
    let mut interactive: Vec<PageElement> = Vec::with_capacity(candidates.len());
    for (slot, candidate) in candidates.iter_mut().enumerate() {
        let node = &tree.nodes[candidate.node_index];
        candidate.element_slot = slot;
        let r#ref = format!("e{}", slot + 1);

        // The credential value never enters the model, not even when AX hands
        // us the plaintext. A password box with `value: "hunter2"` must reach
        // the agent as a field it may fill but cannot read.
        let value = match candidate.credential {
            CredentialClass::None => node.value.clone(),
            _ => None,
        };

        interactive.push(PageElement {
            r#ref,
            role: node.role.clone(),
            name: node.name.clone(),
            value,
            credential: candidate.credential,
            actions: actions_for(candidate.affordance),
            enabled: node.is_enabled(),
            visible: node.is_visible(),
            confidence: candidate.confidence,
            bounds: None,
            frame_id: None,
            ordinal: None,
        });
    }
    stats.elements_emitted = interactive.len() as u32;
    stats.truncated = stats.dropped_elements > 0;

    // Pass 3: group. A container with a name that holds two or more actionable
    // descendants becomes an entity, which is what makes "ten Download buttons"
    // resolvable.
    let (mut entities, mut relationships) = build_entities(tree, &candidates, options, &mut stats);

    // Ordinals are the agent-facing index within an entity ("candidate #2"),
    // so they are assigned after grouping rather than guessed per node.
    assign_ordinals(&candidates, &entities, &mut interactive);

    entities.truncate(options.max_entities);
    if entities.len() < stats.entities_emitted as usize {
        stats.dropped_entities = stats.entities_emitted - entities.len() as u32;
        stats.truncated = true;
        stats.entities_emitted = entities.len() as u32;
        relationships.retain(|r| entities.iter().any(|e| e.id == r.to));
    }
    stats.entities_emitted = entities.len() as u32;

    AxTranslation {
        interactive,
        candidates,
        entities,
        relationships,
        stats,
    }
}

/// Build one entity per named container that holds actionable descendants.
fn build_entities(
    tree: &AxTree,
    candidates: &[Candidate],
    options: &TranslateOptions,
    stats: &mut TranslationStats,
) -> (Vec<PageEntity>, Vec<Relationship>) {
    let mut entities: Vec<PageEntity> = Vec::new();
    let mut relationships: Vec<Relationship> = Vec::new();

    // Deepest-first: the innermost named container is the most specific label,
    // and "Alpine Drone 4K" beats a generic outer "Results" group.
    let mut containers: Vec<usize> = (0..tree.nodes.len())
        .filter(|i| {
            let node = &tree.nodes[*i];
            is_container(&node.role)
                && node.name.as_deref().is_some_and(|n| !n.trim().is_empty())
                && node.is_visible()
        })
        .collect();
    containers.sort_by_key(|i| std::cmp::Reverse(tree.nodes[*i].depth));

    let mut assigned: HashSet<usize> = HashSet::new();

    for container_index in containers {
        if entities.len() >= options.max_entities {
            break;
        }
        let label = match tree.nodes[container_index].name.clone() {
            Some(name) => name,
            None => continue,
        };

        // Actionable descendants of this container that are not already claimed
        // by a deeper, more specific container.
        let members: Vec<&Candidate> = candidates
            .iter()
            .filter(|c| {
                !assigned.contains(&c.node_index)
                    && is_descendant(tree, container_index, c.node_index)
            })
            .collect();

        // A named container holding no actionable node is not a result; it is
        // chrome. A named container holding one is still kept: on a real result
        // page each card is a group with a single "Download", and dropping it
        // would put ten indistinguishable buttons back into the model. The
        // deepest-first order plus `assigned` means an outer group yields once
        // its inner, more specific group has claimed the member.
        if members.is_empty() {
            continue;
        }

        let entity_id = format!("entity-{}", entities.len() + 1);
        let mut refs: BTreeMap<String, String> = BTreeMap::new();
        let mut fields: BTreeMap<String, MediaField> = BTreeMap::new();

        for member in &members {
            assigned.insert(member.node_index);
            let element = &tree.nodes[member.node_index];
            let r#ref = format!("e{}", member.element_slot + 1);

            // Key by name when the entity has one unique name per action, so
            // the agent can say "this entity's download" rather than guessing
            // between two refs.
            let key = element
                .name
                .clone()
                .unwrap_or_else(|| element.role.clone())
                .to_lowercase();
            let key = if refs.contains_key(&key) {
                format!("{key}#{}", refs.len())
            } else {
                key
            };
            refs.insert(key, r#ref.clone());
            relationships.push(Relationship {
                from: r#ref,
                to: entity_id.clone(),
                kind: "contained_by".to_string(),
            });

            if let Some(value) = element.value.as_ref() {
                if member.credential == CredentialClass::None {
                    fields.insert(
                        element.role.clone(),
                        MediaField {
                            value: Some(value.clone()),
                            verified: true,
                        },
                    );
                }
            }
        }

        entities.push(PageEntity {
            id: entity_id,
            ordinal: 0,
            label: Some(label),
            fields,
            refs,
        });
    }

    (entities, relationships)
}

/// Is `candidate` inside `ancestor`? A node is not inside itself.
fn is_descendant(tree: &AxTree, ancestor: usize, candidate: usize) -> bool {
    let mut cursor = candidate;
    let mut hops = 0usize;
    while let Some(parent_id) = tree.nodes[cursor].parent_node_id.clone() {
        hops += 1;
        if hops > 64 {
            return false;
        }
        match tree.nodes.iter().position(|n| n.node_id == parent_id) {
            Some(next) if next != cursor => {
                if next == ancestor {
                    return true;
                }
                cursor = next;
            }
            _ => return false,
        }
    }
    false
}

/// Number each element within its entity, 1-based, in document order.
fn assign_ordinals(
    candidates: &[Candidate],
    entities: &[PageEntity],
    interactive: &mut [PageElement],
) {
    let mut seen: HashMap<&str, u32> = HashMap::new();
    for candidate in candidates {
        let r#ref = format!("e{}", candidate.element_slot + 1);
        let Some(entity) = entities
            .iter()
            .find(|entity| entity.refs.values().any(|r| *r == r#ref))
        else {
            continue;
        };
        let counter = seen.entry(entity.id.as_str()).or_insert(0);
        *counter += 1;
        if let Some(element) = interactive.get_mut(candidate.element_slot) {
            element.ordinal = Some(*counter);
        }
    }
}

/// Bounds helper kept here so downstream geometry can reuse the invariant.
pub fn bounds_from_rect(x: f64, y: f64, width: f64, height: f64) -> Option<Bounds> {
    if width <= 0.0 || height <= 0.0 || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let bounds = Bounds {
        x,
        y,
        width,
        height,
        center_x: x + width / 2.0,
        center_y: y + height / 2.0,
    };
    // The centre is computed from the box, so it is inside by construction.
    // Asserting it keeps a future geometry source honest.
    debug_assert!(bounds.centre_is_inside());
    bounds.centre_is_inside().then_some(bounds)
}

/// Convenience: does this element carry a secret?
pub fn is_credential(element: &PageElement) -> bool {
    element.credential != CredentialClass::None
}

/// Serialise an element for a test or a debug dump. Kept as a function so the
/// "no CDP ids in the model" property has a single obvious place to be checked.
pub fn element_to_json(element: &PageElement) -> Value {
    serde_json::to_value(element).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::cdp::ax_extract::parse_ax_tree;

    fn translate_tree(json: &str) -> AxTranslation {
        let tree = parse_ax_tree(json).expect("tree parses");
        translate(&tree, &TranslateOptions::default())
    }

    /// Ten identical buttons on ten cards. The whole point of the model.
    fn ten_download_cards() -> String {
        let mut nodes = String::from(r#"{"nodes":[{"nodeId":"root","role":"RootWebArea","name":"Search"}"#);
        for i in 0..10u32 {
            let card = i + 1;
            let button = 100 + i;
            nodes.push_str(&format!(
                r#",{{"nodeId":"c{card}","role":"group","name":"Clip {card}","parentId":"root"}},
                    {{"nodeId":"b{button}","role":"button","name":"Download","parentId":"c{card}"}}"#
            ));
        }
        nodes.push_str("]}");
        nodes
    }

    #[test]
    fn emits_only_actionable_nodes() {
        let t = translate_tree(
            r#"{"nodes":[
                 {"nodeId":"1","role":"StaticText","name":"Some prose"},
                 {"nodeId":"2","role":"button","name":"Go"}]}"#,
        );
        assert_eq!(t.interactive.len(), 1);
        assert_eq!(t.interactive[0].role, "button");
        assert_eq!(t.stats.dropped_elements, 0);
    }

    #[test]
    fn maps_roles_to_actions() {
        let t = translate_tree(
            r#"{"nodes":[
                 {"nodeId":"1","role":"button","name":"Go"},
                 {"nodeId":"2","role":"textbox","name":"Query"},
                 {"nodeId":"3","role":"combobox","name":"Sort"},
                 {"nodeId":"4","role":"link","name":"Next"}]}"#,
        );
        let actions = |role: &str| {
            t.interactive
                .iter()
                .find(|e| e.role == role)
                .map(|e| e.actions.clone())
                .unwrap_or_default()
        };
        assert_eq!(actions("button"), vec!["click"]);
        assert_eq!(actions("textbox"), vec!["click", "type"]);
        assert_eq!(actions("combobox"), vec!["click", "type", "select"]);
        assert_eq!(actions("link"), vec!["click"]);
    }

    /// The live blocker for `research_start`: DuckDuckGo's home search field is
    /// an ARIA combobox, and a select-only mapping left it with no `type`
    /// affordance, so the coordinator refused to search a page that had a search
    /// box in plain sight.
    #[test]
    fn an_editable_combobox_is_typable() {
        let t = translate_tree(
            r#"{"nodes":[{"nodeId":"1","role":"combobox","name":"Search"}]}"#,
        );
        let field = &t.interactive[0];
        assert!(
            field.actions.contains(&"type".to_string()),
            "an editable combobox must accept text: {:?}",
            field.actions
        );
    }

    #[test]
    fn hidden_elements_are_not_emitted_by_default() {
        let t = translate_tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","name":"Hidden","properties":[
                 {"name":"hidden","value":{"value":true}}]}]}"#,
        );
        assert!(t.interactive.is_empty());

        let tree = parse_ax_tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","name":"Hidden","properties":[
                 {"name":"hidden","value":{"value":true}}]}]}"#,
        )
        .unwrap();
        let opts = TranslateOptions {
            include_invisible: true,
            ..Default::default()
        };
        assert_eq!(translate(&tree, &opts).interactive.len(), 1);
    }

    #[test]
    fn disabled_elements_are_emitted_but_marked_inert() {
        let t = translate_tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","name":"Buy","properties":[
                 {"name":"disabled","value":{"value":{"value":true}}}]}]}"#,
        );
        assert_eq!(t.interactive.len(), 1, "the agent should see it exists");
        assert!(!t.interactive[0].enabled, "and see it cannot be pressed");
    }

    #[test]
    fn refs_are_sequential_and_unique() {
        let t = translate_tree(&ten_download_cards());
        let refs: Vec<&str> = t.interactive.iter().map(|e| e.r#ref.as_str()).collect();
        let unique: HashSet<&&str> = refs.iter().collect();
        assert_eq!(refs.len(), 10);
        assert_eq!(unique.len(), 10);
        assert_eq!(refs[0], "e1");
        assert_eq!(refs[9], "e10");
    }

    /// The headline capability: ten "Download" buttons, each attributable.
    #[test]
    fn ten_identical_downloads_become_ten_labelled_entities() {
        let t = translate_tree(&ten_download_cards());

        assert_eq!(t.interactive.len(), 10);
        assert_eq!(t.entities.len(), 10);
        assert_eq!(t.relationships.len(), 10);

        let mut labels: Vec<String> = t
            .entities
            .iter()
            .filter_map(|e| e.label.clone())
            .collect();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), 10, "no two entities may share a label");
        assert_eq!(labels[0], "Clip 1");
        // Sorted lexicographically, so "Clip 10" lands second.
        assert!(labels.contains(&"Clip 10".to_string()));

        // Every element belongs to exactly one entity, so a ref is never
        // ambiguous between two result cards.
        let mut owners: HashMap<&str, usize> = HashMap::new();
        for relationship in &t.relationships {
            *owners.entry(relationship.from.as_str()).or_insert(0) += 1;
            assert_eq!(relationship.kind, "contained_by");
        }
        assert_eq!(owners.len(), 10);
        assert!(owners.values().all(|count| *count == 1));
    }

    #[test]
    fn entity_refs_address_elements_by_name() {
        let t = translate_tree(&ten_download_cards());
        let entity = &t.entities[0];
        let download_ref = entity.refs.get("download").expect("named ref");
        assert!(t
            .interactive
            .iter()
            .any(|e| &e.r#ref == download_ref && e.name.as_deref() == Some("Download")));
    }

    #[test]
    fn ordinals_are_one_based_within_entity() {
        let t = translate_tree(
            r#"{"nodes":[
                 {"nodeId":"r","role":"RootWebArea"},
                 {"nodeId":"c","role":"group","name":"Card","parentId":"r"},
                 {"nodeId":"b1","role":"button","name":"Download","parentId":"c"},
                 {"nodeId":"b2","role":"button","name":"Preview","parentId":"c"}]}"#,
        );
        assert_eq!(t.entities.len(), 1);
        let ordinals: Vec<Option<u32>> = t.interactive.iter().map(|e| e.ordinal).collect();
        assert_eq!(ordinals, vec![Some(1), Some(2)]);
    }

    /// A single control in a labelled group is still surfaced. On a real
    /// results page every card is a group with exactly one "Download", so
    /// demanding two members would destroy the disambiguation we need.
    #[test]
    fn a_lone_control_in_a_group_keeps_its_container_label() {
        let t = translate_tree(
            r#"{"nodes":[
                 {"nodeId":"r","role":"RootWebArea"},
                 {"nodeId":"c","role":"group","name":"Toolbar","parentId":"r"},
                 {"nodeId":"b1","role":"button","name":"Go","parentId":"c"}]}"#,
        );
        assert_eq!(t.interactive.len(), 1, "still actionable");
        assert_eq!(t.entities.len(), 1, "and still labelled");
        assert_eq!(t.entities[0].label.as_deref(), Some("Toolbar"));
    }

    /// The deeper, more specific container wins, so the agent gets "Card" and
    /// not the outer "Results" heading that contains it.
    #[test]
    fn the_deepest_named_container_wins() {
        let t = translate_tree(
            r#"{"nodes":[
                 {"nodeId":"r","role":"RootWebArea","name":"Results"},
                 {"nodeId":"c","role":"group","name":"Card","parentId":"r"},
                 {"nodeId":"b1","role":"button","name":"Download","parentId":"c"},
                 {"nodeId":"b2","role":"button","name":"Preview","parentId":"c"}]}"#,
        );
        assert_eq!(t.entities.len(), 1);
        assert_eq!(
            t.entities[0].label.as_deref(),
            Some("Card"),
            "the outer group must not also claim these members"
        );
    }

    #[test]
    fn unnamed_containers_are_not_entities() {
        let t = translate_tree(
            r#"{"nodes":[
                 {"nodeId":"r","role":"RootWebArea"},
                 {"nodeId":"c","role":"group","parentId":"r"},
                 {"nodeId":"b1","role":"button","name":"Download","parentId":"c"},
                 {"nodeId":"b2","role":"button","name":"Download","parentId":"c"}]}"#,
        );
        assert!(t.entities.is_empty(), "no label means nothing to disambiguate");
        assert_eq!(t.interactive.len(), 2);
    }

    // ---- credential classification -------------------------------------

    /// The live false positive that stopped `research_start` on DuckDuckGo's
    /// home page: a marketing *button* whose accessible name happens to contain
    /// the word "password". Matching the word anywhere on the page reported an
    /// auth wall where there is none, so the run refused before typing.
    #[test]
    fn a_marketing_button_named_after_a_password_manager_is_not_a_credential() {
        let t = translate_tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","name":"A simple, secure password manager"},
                        {"nodeId":"2","role":"textbox","name":"Search"}]}"#,
        );
        let promo = t.interactive.iter().find(|e| e.name.as_deref() == Some("A simple, secure password manager"));
        assert!(promo.is_some(), "the promo button should still be a clickable element");
        assert_eq!(promo.expect("checked above").credential, CredentialClass::None);
        assert!(!is_credential(promo.expect("checked above")));
        // The real search box is untouched and still typable.
        let box_field = t
            .interactive
            .iter()
            .find(|e| e.role == "textbox")
            .expect("the search box is still interactive");
        assert_eq!(box_field.credential, CredentialClass::None);
    }

    #[test]
    fn password_value_never_enters_the_model() {
        let t = translate_tree(
            r#"{"nodes":[{"nodeId":"1","role":"textbox","name":"Password","value":"hunter2"}]}"#,
        );
        let field = &t.interactive[0];
        assert_eq!(field.credential, CredentialClass::Password);
        assert_eq!(field.value, None, "the plaintext must not survive translation");
        assert!(is_credential(field));
    }

    /// AX alone does not mark password fields; the DOM hint must carry it.
    #[test]
    fn dom_input_type_password_is_classified_even_with_a_benign_name() {
        let tree = parse_ax_tree(
            r#"{"nodes":[{"nodeId":"1","role":"textbox","name":"Search",
                 "backendDOMNodeId":42,"value":"abc"}]}"#,
        )
        .unwrap();
        let mut dom_hints = HashMap::new();
        dom_hints.insert(
            "42".to_string(),
            DomHint {
                input_type: Some("password".to_string()),
                ..Default::default()
            },
        );
        let t = translate(
            &tree,
            &TranslateOptions {
                dom_hints,
                ..Default::default()
            },
        );
        assert_eq!(t.interactive[0].credential, CredentialClass::Password);
        assert_eq!(t.interactive[0].value, None);
    }

    #[test]
    fn dom_facts_beat_a_misleading_name() {
        let tree = parse_ax_tree(
            r#"{"nodes":[{"nodeId":"1","role":"textbox","name":"Password",
                 "backendDOMNodeId":7}]}"#,
        )
        .unwrap();
        let mut dom_hints = HashMap::new();
        dom_hints.insert(
            "7".to_string(),
            DomHint {
                input_type: Some("email".to_string()),
                ..Default::default()
            },
        );
        let t = translate(
            &tree,
            &TranslateOptions {
                dom_hints,
                ..Default::default()
            },
        );
        assert_eq!(
            t.interactive[0].credential,
            CredentialClass::None,
            "a field named Password is often a username field"
        );
    }

    #[test]
    fn one_time_codes_are_not_mistaken_for_passwords() {
        let t = translate_tree(
            r#"{"nodes":[
                 {"nodeId":"1","role":"textbox","name":"One-time code"},
                 {"nodeId":"2","role":"textbox","name":"Verification code"},
                 {"nodeId":"3","role":"textbox","name":"Password"}]}"#,
        );
        assert_eq!(t.interactive[0].credential, CredentialClass::Otp);
        assert_eq!(t.interactive[1].credential, CredentialClass::Otp);
        assert_eq!(t.interactive[2].credential, CredentialClass::Password);
        assert!(t.interactive.iter().all(|e| e.value.is_none()));
    }

    #[test]
    fn payment_fields_are_classified() {
        let t = translate_tree(
            r#"{"nodes":[
                 {"nodeId":"1","role":"textbox","name":"Card number"},
                 {"nodeId":"2","role":"textbox","name":"CVC"}]}"#,
        );
        assert_eq!(t.interactive[0].credential, CredentialClass::Card);
        assert_eq!(t.interactive[1].credential, CredentialClass::Cvc);
        assert!(t.interactive.iter().all(|e| e.value.is_none()));
    }

    #[test]
    fn autocomplete_hints_are_honoured() {
        let tree = parse_ax_tree(
            r#"{"nodes":[
                 {"nodeId":"1","role":"textbox","name":"Field","backendDOMNodeId":1},
                 {"nodeId":"2","role":"textbox","name":"Field","backendDOMNodeId":2},
                 {"nodeId":"3","role":"textbox","name":"Field","backendDOMNodeId":3}]}"#,
        )
        .unwrap();
        let mut dom_hints = HashMap::new();
        for (id, autocomplete) in [("1", "one-time-code"), ("2", "cc-number"), ("3", "cc-csc")] {
            dom_hints.insert(
                id.to_string(),
                DomHint {
                    autocomplete: Some(autocomplete.to_string()),
                    ..Default::default()
                },
            );
        }
        let t = translate(
            &tree,
            &TranslateOptions {
                dom_hints,
                ..Default::default()
            },
        );
        assert_eq!(t.interactive[0].credential, CredentialClass::Otp);
        assert_eq!(t.interactive[1].credential, CredentialClass::Card);
        assert_eq!(t.interactive[2].credential, CredentialClass::Cvc);
    }

    #[test]
    fn ordinary_fields_are_not_credentials() {
        let t = translate_tree(
            r#"{"nodes":[{"nodeId":"1","role":"textbox","name":"Search footage","value":"drone"}]}"#,
        );
        assert_eq!(t.interactive[0].credential, CredentialClass::None);
        assert_eq!(
            t.interactive[0].value.as_deref(),
            Some("drone"),
            "non-secret values stay readable"
        );
    }

    // ---- the id boundary ------------------------------------------------

    /// The architectural invariant, asserted rather than documented.
    #[test]
    fn backend_node_id_never_reaches_the_model() {
        let t = translate_tree(
            r#"{"nodes":[{"nodeId":"1","role":"button","name":"Go","backendDOMNodeId":4242}]}"#,
        );
        let json = element_to_json(&t.interactive[0]).to_string();
        assert!(!json.contains("4242"), "CDP backend id leaked: {json}");
        assert!(!json.contains("backend"), "CDP backend id leaked: {json}");
        assert!(!json.contains("nodeId"), "CDP node id leaked: {json}");
    }

    #[test]
    fn refs_carry_no_cdp_identifiers() {
        let t = translate_tree(&ten_download_cards());
        for element in &t.interactive {
            assert!(element.r#ref.starts_with('e'));
            assert!(element.r#ref[1..].chars().all(|c| c.is_ascii_digit()));
        }
    }

    // ---- budget ---------------------------------------------------------

    #[test]
    fn truncation_is_recorded_not_silent() {
        let tree = parse_ax_tree(&ten_download_cards()).unwrap();
        let t = translate(
            &tree,
            &TranslateOptions {
                max_elements: 4,
                ..Default::default()
            },
        );
        assert_eq!(t.interactive.len(), 4);
        assert!(t.stats.truncated);
        assert_eq!(t.stats.dropped_elements, 6);
        assert_eq!(t.stats.ax_scanned, 21);
    }

    #[test]
    fn untruncated_output_is_not_flagged() {
        let t = translate_tree(&ten_download_cards());
        assert!(!t.stats.truncated);
        assert_eq!(t.stats.dropped_elements, 0);
        assert_eq!(t.stats.elements_emitted, 10);
        assert_eq!(t.stats.entities_emitted, 10);
    }

    // ---- geometry contract ---------------------------------------------

    #[test]
    fn bounds_are_absent_until_geometry_runs() {
        let t = translate_tree(&ten_download_cards());
        assert!(t.interactive.iter().all(|e| e.bounds.is_none()));
    }

    #[test]
    fn bounds_from_rect_respects_the_centre_invariant() {
        let bounds = bounds_from_rect(10.0, 20.0, 100.0, 50.0).expect("bounds");
        assert_eq!(bounds.center_x, 60.0);
        assert_eq!(bounds.center_y, 45.0);
        assert!(bounds.centre_is_inside());
    }

    #[test]
    fn degenerate_rects_are_rejected() {
        assert!(bounds_from_rect(0.0, 0.0, 0.0, 10.0).is_none());
        assert!(bounds_from_rect(0.0, 0.0, 10.0, 0.0).is_none());
        assert!(bounds_from_rect(f64::NAN, 0.0, 10.0, 10.0).is_none());
    }
}