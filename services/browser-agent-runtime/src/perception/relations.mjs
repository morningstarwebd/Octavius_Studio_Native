// `perception/relations.mjs` - real `relationships` for the PageModel (§5.3).
//
// `relationships` was declared in `page-model.mjs`, typed in Rust
// (`perception/model.rs:389`), advertised by the L2/L3 table as "entities,
// relations" - and then set to `[]` on every perceive. So a model reasoning over
// `relationships` was reasoning over a constant, and the honest-looking field was
// in fact a lie by omission: it read as "this page has no connections", when the
// truth was "we never looked".
//
// Everything here is derived from structure the L2 capture already produced. No
// extra CDP calls, which is what makes it L3: L3 costs nothing extra because it
// runs on data L2 already captured.
//
// The kinds, and why each is *structural* rather than inferred:
//
//   | kind         | from -> to        | what it asserts                          |
//   |--------------|-------------------|------------------------------------------|
//   | `contains`   | entity -> element | the element is inside that result card   |
//   | `labelled-by`| element -> entity | the element is the card's title           |
//   | `downloads`  | element -> entity | the element is that card's download       |
//   | `opens`      | element -> entity | the element is that card's link           |
//   | `activates`  | element -> entity | the element is that card's other action   |
//   | `navigates-to`| element -> href  | the link's resolved destination           |
//   | `sibling-of` | entity -> entity  | two results rendered in the same parent   |
//   | `within-frame`| element -> frameId| the element lives in an embedded frame     |
//
// Nothing here claims a *semantic* link ("this video is by that creator"). That
// would be inference, and §88 hard-locks the perception engine out of inference -
// so the strongest relation asserted is structural containment, which is read
// rather than guessed.

/**
 * @typedef {object} Relation
 * @property {string} from
 * @property {string} to
 * @property {string} kind
 */

/** Roles that navigate, and therefore have a real destination. */
const NAV_ROLES = new Set(["link", "button", "menuitem", "tab", "option"]);

/** The kinds, so the model gets a closed vocabulary rather than free text. */
export const RELATION_KINDS = Object.freeze([
	"contains",
	"labelled-by",
	"downloads",
	"opens",
	"activates",
	"navigates-to",
	"sibling-of",
	"within-frame",
]);

/** Ceilings. A relations list is the one part of the model that can grow as O(n²). */
export const MAX_RELATIONSHIPS = 200;

/**
 * Build the relations for one perceive.
 *
 * @param {object} input
 * @param {any[]} input.entities from `assembleEntities`
 * @param {any[]} input.elements the normalised element list (refs attached)
 * @param {any[]} input.cards from `detectCards`, for sibling detection
 * @param {number} [input.max]
 * @returns {{relationships: Relation[], stats: {total: number, emitted: number, dropped: number, byKind: Record<string, number>}}}
 */
export function buildRelationships({ entities = [], elements = [], cards = [], max = MAX_RELATIONSHIPS }) {
	/** @type {Relation[]} */
	const out = [];
	/** @type {Record<string, number>} */
	const byKind = {};

	/**
	 * @param {string} from
	 * @param {string} to
	 * @param {string} kind
	 */
	const add = (from, to, kind) => {
		if (!from || !to || from === to) return;
		byKind[kind] = (byKind[kind] ?? 0) + 1;
		out.push({ from, to, kind });
	};

	// --- entity -> its own members -------------------------------------
	// The strongest and most useful relation on a results page: which control
	// belongs to which result. Without it, a model handed 8 media cards and 40
	// buttons has to guess that "Download 3" belongs to card 3, which is the exact
	// reasoning failure `ordinal` exists to prevent.
	/** @type {Map<string, any>} */
	const entityByRef = new Map();
	for (const entity of entities) {
		const refs = entity?.refs ?? {};
		for (const [slot, ref] of Object.entries(refs)) {
			if (typeof ref === "string" && ref) entityByRef.set(ref, entity);
		}
	}

	for (const element of elements) {
		const ref = element?.ref;
		if (!ref) continue;

		// `contains` / `navigates-to` / `within-frame`
		const href = typeof element.href === "string" ? element.href : "";
		if (href && NAV_ROLES.has(String(element.role))) {
			add(ref, href, "navigates-to");
		}
		if (element.frameId) {
			add(ref, String(element.frameId), "within-frame");
		}

		// The slot the element fills decides the kind. `refs` is keyed by role,
		// and those keys were assigned with the page's own vocabulary ("download",
		// "open", "action", "card") rather than a generic index.
		const entity = entityByRef.get(ref);
		if (!entity) continue;
		const slot = Object.entries(entity.refs ?? {}).find(([, value]) => value === ref)?.[0];
		switch (slot) {
			case "card":
				add(entity.id, ref, "contains");
				break;
			case "open":
				add(ref, entity.id, "opens");
				break;
			case "download":
				add(ref, entity.id, "downloads");
				break;
			case "action":
				add(ref, entity.id, "activates");
				break;
			default:
				add(entity.id, ref, "contains");
		}
	}

	// --- entity -> its label --------------------------------------------
	// `entity.label` is the accessible name of whatever element carries it. A
	// labelled-by edge is what lets a model answer "what is result 3 called"
	// without re-deriving it from the fields it already has.
	for (const entity of entities) {
		const labelRef = entity?.refs?.label;
		if (typeof labelRef === "string" && labelRef) {
			add(labelRef, entity.id, "labelled-by");
		}
	}

	// --- sibling-of ------------------------------------------------------
	// Two entities under one container are peers. This is deliberately NOT emitted
	// as a clique: 8 results in one grid would produce 28 sibling edges and swamp
	// every relation that matters. Each entity is related only to the *first* peer
	// of its container, which is enough to say "these are a set" at O(n) instead of
	// O(n²) - the same reason a `<ul>` exposes one parent rather than every pair.
	/** @type {Map<string, string[]>} */
	const byContainer = new Map();
	for (const card of cards ?? []) {
		for (const container of card?.elements ?? []) {
			const key = String(container.backendNodeId ?? container.ref ?? "");
			if (!key) continue;
			const list = byContainer.get(key) ?? [];
			for (const member of [container, ...(container.childBackendNodeIds ?? [])]) {
				const ref = refOfMember(member);
				if (ref) list.push(ref);
			}
			byContainer.set(key, list);
		}
	}
	/**
	 * The entity a member belongs to, if any.
	 * @param {any} member
	 * @returns {string | null}
	 */
	function refOfMember(member) {
		const ref = member?.ref;
		if (!ref) return null;
		return entityByRef.get(ref)?.id ?? null;
	}
	for (const members of byContainer.values()) {
		const ids = [...new Set(members.filter(Boolean))];
		if (ids.length < 2) continue;
		for (const id of ids.slice(1)) add(ids[0], id, "sibling-of");
	}

	// --- report, then bound ---------------------------------------------
	const emitted = out.slice(0, max);
	const dropped = out.length - emitted.length;
	// Truncation is reported rather than hidden: a model that sees 200 relations
	// and is told there were 240 learns something real. One that sees 200 and is
	// told nothing concludes the page has exactly 200.
	if (dropped > 0) {
		// Ordered so the structurally important edges survive the cap: entity
		// membership (`contains`, `downloads`, `opens`, `activates`) is what the
		// model needs to act, while `sibling-of` is contextual. Sorting by a
		// priority table rather than by insertion order also keeps the cut stable
		// across perceives, so the same page does not return a different 200 rows
		// each time.
		const PRIORITY = /** @type {Record<string, number>} */ ({
			contains: 0,
			downloads: 1,
			opens: 2,
			activates: 3,
			"labelled-by": 4,
			"navigates-to": 5,
			"within-frame": 6,
			"sibling-of": 7,
		});
		emitted.sort((a, b) => (PRIORITY[a.kind] ?? 9) - (PRIORITY[b.kind] ?? 9));
	}
	return {
		relationships: emitted,
		stats: { total: out.length, emitted: emitted.length, dropped, byKind },
	};
}