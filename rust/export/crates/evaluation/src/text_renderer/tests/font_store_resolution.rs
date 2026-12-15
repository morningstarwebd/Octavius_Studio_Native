//! TEXT-001(a): deterministic font-face resolution.
//!
//! Regression context: word styles arrive as `"normal"` while registered
//! faces carry `"regular"`/`"italic"`. The exact-match step therefore always
//! missed and the same-weight fallback returned the first face in HashMap
//! iteration order — a per-store coin flip re-rolled on every edit rebuild.
//! These tests pin: canonical style normalization, explicit italic/regular
//! preservation, deterministic precedence across insertion orders and
//! rebuilds, missing-face fallback, and malformed registrations.

use super::*;

fn inter_face(weight: u16, style: &str) -> &'static [u8] {
	bundled_font_faces("Inter")
		.expect("Inter is bundled")
		.iter()
		.find(|f| f.weight == weight && f.style == style)
		.unwrap_or_else(|| panic!("no bundled Inter face {weight}/{style}"))
		.bytes
}

fn store_with(faces: &[(u16, &str, &[u8])]) -> FontStore {
	let mut store = FontStore::new();
	for (weight, style, bytes) in faces {
		store.load_font("Inter", *weight, style, bytes.to_vec());
	}
	store
}

fn resolved(store: &FontStore, weight: u16, style: &str) -> (u16, String) {
	let key = store
		.get_font_key("Inter", weight, style)
		.expect("resolution must fall back inside the family");
	(key.weight, key.style)
}

#[test]
fn normal_request_resolves_to_regular_face() {
	let regular = inter_face(400, "regular");
	let italic = inter_face(400, "italic");
	for order in [
		vec![(400, "regular", regular), (400, "italic", italic)],
		vec![(400, "italic", italic), (400, "regular", regular)],
	] {
		let store = store_with(&order);
		assert_eq!(
			resolved(&store, 400, "normal"),
			(400, "regular".to_string()),
			"'normal' must canonicalize to the regular face (order {order:?})",
			order = order.iter().map(|f| f.1).collect::<Vec<_>>()
		);
	}
}

#[test]
fn explicit_italic_and_regular_requests_are_preserved() {
	let regular = inter_face(400, "regular");
	let italic = inter_face(400, "italic");
	let bold = inter_face(700, "regular");
	for order in [
		vec![
			(400, "regular", regular),
			(400, "italic", italic),
			(700, "regular", bold),
		],
		vec![
			(700, "regular", bold),
			(400, "italic", italic),
			(400, "regular", regular),
		],
	] {
		let store = store_with(&order);
		assert_eq!(resolved(&store, 400, "italic"), (400, "italic".to_string()));
		assert_eq!(resolved(&store, 400, "regular"), (400, "regular".to_string()));
		assert_eq!(resolved(&store, 400, "oblique"), (400, "italic".to_string()));
		assert_eq!(resolved(&store, 400, "NORMAL"), (400, "regular".to_string()));
		assert_eq!(resolved(&store, 400, " Normal "), (400, "regular".to_string()));
		assert_eq!(resolved(&store, 400, ""), (400, "regular".to_string()));
	}
}

#[test]
fn resolution_is_identical_across_rebuilds_and_insertion_orders() {
	let faces: &[(u16, &str, &[u8])] = &[
		(400, "regular", inter_face(400, "regular")),
		(500, "regular", inter_face(500, "regular")),
		(600, "regular", inter_face(600, "regular")),
		(700, "regular", inter_face(700, "regular")),
		(400, "italic", inter_face(400, "italic")),
	];
	let mut reversed = faces.to_vec();
	reversed.reverse();
	let mut outcomes = std::collections::HashSet::new();
	for build in 0..30 {
		let order: Vec<_> = if build % 2 == 0 { faces.to_vec() } else { reversed.clone() };
		let store = store_with(&order);
		outcomes.insert(resolved(&store, 400, "normal"));
		outcomes.insert(resolved(&store, 400, "italic"));
		outcomes.insert(resolved(&store, 700, "normal"));
	}
	// Exactly the three explicit resolutions, nothing order-dependent.
	assert_eq!(
		outcomes,
		[
			(400, "regular".to_string()),
			(400, "italic".to_string()),
			(700, "regular".to_string()),
		]
		.into_iter()
		.collect()
	);
}

#[test]
fn missing_requested_face_falls_back_deterministically() {
	// Only an italic face exists: a normal request must land on it (only
	// candidate), never on the bundled fallback, in either registration.
	let italic = inter_face(400, "italic");
	let store = store_with(&[(400, "italic", italic)]);
	assert_eq!(resolved(&store, 400, "normal"), (400, "italic".to_string()));

	// Only a regular 400 exists: heavy italic request falls to closest
	// weight + style mismatch, deterministically.
	let regular = inter_face(400, "regular");
	let store = store_with(&[(400, "regular", regular)]);
	assert_eq!(resolved(&store, 900, "italic"), (400, "regular".to_string()));
}

#[test]
fn closest_weight_tie_break_is_deterministic() {
	// 500 and 700 are equidistant from a 600 request with no 600 face;
	// precedence prefers the bolder face, regardless of insertion order.
	let medium = inter_face(500, "regular");
	let bold = inter_face(700, "regular");
	for order in [
		vec![(500, "regular", medium), (700, "regular", bold)],
		vec![(700, "regular", bold), (500, "regular", medium)],
	] {
		let store = store_with(&order);
		assert_eq!(resolved(&store, 600, "normal"), (700, "regular".to_string()));
	}
}

#[test]
fn duplicate_same_weight_faces_resolve_identically_in_both_orders() {
	// Conflicting metadata: italic bytes labelled "normal", regular bytes
	// labelled "regular". Both canonicalize alike, so the bytes cannot be
	// told apart by metadata — but the choice must still be identical in
	// both insertion orders (raw-style tie-break), never HashMap-random.
	let entries: &[(u16, &str, &[u8])] = &[
		(400, "normal", inter_face(400, "italic")),
		(400, "regular", inter_face(400, "regular")),
	];
	let mut reversed = entries.to_vec();
	reversed.reverse();
	let a = resolved(&store_with(entries), 400, "normal");
	let b = resolved(&store_with(&reversed), 400, "normal");
	assert_eq!(a, b, "duplicate-face resolution must not depend on order");
}

#[test]
fn malformed_or_incomplete_registration_never_poisons_resolution() {
	let mut store = FontStore::new();
	store.load_font("Inter", 400, "regular", Vec::new());
	store.load_font("Inter", 400, "italic", b"not a font".to_vec());
	assert_eq!(store.font_count(), 0, "unparseable faces must not register");
	// Bundled fallback still guarantees a face, and a later valid
	// registration resolves normally afterwards.
	assert!(store.get_font("Inter", 400, "normal").is_some());
	store.load_font("Inter", 400, "regular", inter_face(400, "regular").to_vec());
	assert_eq!(resolved(&store, 400, "normal"), (400, "regular".to_string()));
}

#[test]
fn canonical_style_name_folds_normal_vocabulary() {
	assert_eq!(canonical_style_name("normal"), "regular");
	assert_eq!(canonical_style_name("NORMAL"), "regular");
	assert_eq!(canonical_style_name(" Regular "), "regular");
	assert_eq!(canonical_style_name(""), "regular");
	assert_eq!(canonical_style_name("italic"), "italic");
	assert_eq!(canonical_style_name("Oblique"), "italic");
	assert_eq!(canonical_style_name("wobbly"), "wobbly");
}
