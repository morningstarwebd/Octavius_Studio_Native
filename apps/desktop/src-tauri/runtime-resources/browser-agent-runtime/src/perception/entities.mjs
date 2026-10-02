// Entity assembly — giving "the second one" something to refer to.
//
// §23, §34, §127. The problem this solves is concrete: on a results page the
// model sees `[{role:"button",name:"Download"},{role:"button",name:"Download"},
// …]`. It cannot answer "the second one" because it has no way to know that the
// second Download belongs to the second result. Guessing by position is exactly
// what breaks the moment the page changes.
//
// So elements are grouped into **cards** — repeated sibling structures with the
// same role multiset — and each card becomes an entity with its own child refs.
// Now `video_02 → download → e19` is a fact, not an inference.
//
// ## §50 is a data-shape requirement, not a prompt requirement
//
// Every media field carries `verified: true | false`. A field the page does not
// expose is `null` with `verified: false` — never a guess. Telling the model
// "duration is unknown" in the *shape* is enforceable; telling it in prose is a
// request, and requests get ignored.

/**
 * @typedef {object} MediaField
 * @property {string | null} value
 * @property {boolean} verified true only when the page actually exposed it
 */

/**
 * @typedef {object} PageEntity
 * @property {string} id e.g. `video_01`
 * @property {number} ordinal 1-based, in document order
 * @property {Record<string, MediaField>} fields
 * @property {Record<string, string>} refs child ref by role, e.g. `{card:"e17", download:"e19"}`
 * @property {string} [label] the best available human label
 */

/** The media fields an entity may carry, and how confident we may be in each. */
const MEDIA_FIELDS = ["title", "creator", "duration", "resolution", "orientation", "thumbnail", "source", "license"];

/** How many elements must share a signature before it counts as a repeated card. */
export const MIN_CARD_MEMBERS = 2;

/**
 * The structural signature of an element, used to group repeated cards.
 *
 * Sorted roles plus the child count, deliberately excluding names: two results
 * both being `<link> + <button> + <img>` is the signal; their *titles* differ,
 * which is exactly what distinguishes one card from the next.
 *
 * @param {any} element
 * @returns {string}
 */
export function signatureOf(element) {
  const children = Array.isArray(element?.childRoles) ? element.childRoles : [];
  return `${element?.role ?? "?"}[${[...children].map(String).sort().join(",")}]`;
}

/**
 * Group elements into repeated cards.
 *
 * A "card" here is a *container* element whose own normalized form appears
 * several times under the same parent. In practice that is the `<div>`/
 * `<article>`/`<li>` wrapper around each result, and its `childRoles` are the
 * normalized descendants.
 *
 * @param {any[]} normalized every normalized element, in document order
 * @returns {{signature: string, parentKey: string, elements: any[]}[]}
 */
export function detectCards(normalized) {
  const elements = normalized ?? [];
  /** @type {Map<string, any[]>} */
  const groups = new Map();

  for (const element of elements) {
    // Only a node that can *contain* things is a card candidate.
    const children = Array.isArray(element.childRoles) ? element.childRoles : [];
    if (!children.length) continue;
    const parentKey = String(element.parentId ?? "");
    const key = `${parentKey}::${signatureOf(element)}`;
    const list = groups.get(key) ?? [];
    list.push(element);
    groups.set(key, list);
  }

  /** @type {{signature: string, parentKey: string, elements: any[]}[]} */
  const cards = [];
  for (const [key, members] of groups) {
    if (members.length < MIN_CARD_MEMBERS) continue;
    const [parentKey, signature] = key.split("::");
    // Document order is the ordinal the model will use, so it must be stable
    // and derived from the input order rather than from Map iteration.
    cards.push({ signature, parentKey, elements: members });
  }
  cards.sort((a, b) => {
    const ai = elements.indexOf(a.elements[0]);
    const bi = elements.indexOf(b.elements[0]);
    return ai - bi;
  });
  return cards;
}

/**
 * @param {number} ordinal
 * @returns {string}
 */
function entityId(ordinal) {
  return `result_${String(ordinal).padStart(2, "0")}`;
}
/**
 * Assemble entities from detected cards.
 *
 * A detected card is a *group* — one repeated structural pattern and the N
 * members that share it. Each MEMBER is one real result, so each member becomes
 * one entity. Producing one entity per group would collapse twenty search
 * results into a single entity and make "the second one" unanswerable.
 *
 * Ordinals are assigned in document order because they are what "the second one"
 * resolves against, so they must not depend on grouping order or Map order.
 *
 * @param {{signature: string, parentKey: string, elements: any[]}[]} cards
 * @param {any[]} normalized used to resolve child refs by backendNodeId
 * @param {{pageStateId?: string, tabId?: string, refOf?: (backendNodeId: number) => string | null}} [context]
 * @returns {PageEntity[]}
 */
export function assembleEntities(cards, normalized, context = {}) {
  const byBackendId = new Map((normalized ?? []).map((/** @type {any} */ e) => [e.backendNodeId, e]));
  const refOf = context.refOf ?? (() => null);

  /** @type {PageEntity[]} */
  const entities = [];
  let ordinal = 0;

  for (const card of cards ?? []) {
    for (const container of card.elements) {
      ordinal += 1;
      const id = entityId(ordinal);
      /** @type {PageEntity} */
      const entity = {
        id,
        ordinal,
        fields: emptyFields(),
        refs: {},
      };

      // The container itself is part of the card.
      const members = [container];
      for (const childRef of container.childBackendNodeIds ?? []) {
        const child = byBackendId.get(Number(childRef));
        if (child) members.push(child);
      }

      for (const member of members) {
        const ref = refOf(member.backendNodeId);
        if (ref && !entity.refs.card) entity.refs.card = ref;
        if (ref && member.role === "link" && !entity.refs.open) entity.refs.open = ref;
        if (ref && (member.role === "button" || member.role === "link")) {
          if (/download/i.test(String(member.name ?? "")) && !entity.refs.download) {
            entity.refs.download = ref;
          } else if (!entity.refs.action) {
            entity.refs.action = ref;
          }
        }
        // A title is a *label*, not a media field with confidence: it is the
        // thing a human calls this particular result, so it is a better label
        // than any site-wide creator string.
        if (!entity.label && member.role === "link" && member.name) {
          entity.label = String(member.name);
        }
      }

      entities.push(entity);
    }
  }
  return entities;
}

/**
 * Merge `<video>` / `<source>` / poster / download signals into entity fields.
 *
 * Only what the page actually exposes, and only *per entity*. An absent field
 * stays `null` with `verified: false` - this function never infers a duration
 * from a filename.
 *
 * `signalsByEntityId` is keyed by entity id (`"card-3"`, ...). It is deliberately
 * NOT a flat `{duration, creator}` object applied to every entity: the first
 * implementation did exactly that, which meant a single page-level `og:video`
 * would assert that all twenty search results were videos with that duration.
 * Page-level metadata describes the *page*, so attributing it to each card is a
 * fabrication, and §50 makes fabrication the one thing this layer may not do.
 *
 * @param {PageEntity[]} entities
 * @param {Record<string, Record<string, string | null>> | undefined} signalsByEntityId
 * @returns {PageEntity[]}
 */
export function mergeMediaSignals(entities, signalsByEntityId) {
  if (!signalsByEntityId) return entities;
  for (const entity of entities ?? []) {
    const signals = signalsByEntityId[entity.id];
    if (!signals) continue;
    for (const field of MEDIA_FIELDS) {
      const value = signals[field];
      if (value === undefined || value === null || value === "") continue;
      if (entity.fields[field].value === null) {
        entity.fields[field] = { value: String(value), verified: true };
      }
    }
    if (!entity.label && entity.fields.title.value) {
      entity.label = entity.fields.title.value;
    }
  }
  return entities;
}

/**
 * @returns {Record<string, MediaField>}
 */
export function emptyFields() {
  /** @type {Record<string, MediaField>} */
  const fields = {};
  for (const field of MEDIA_FIELDS) fields[field] = { value: null, verified: false };
  return fields;
}

export { MEDIA_FIELDS };
