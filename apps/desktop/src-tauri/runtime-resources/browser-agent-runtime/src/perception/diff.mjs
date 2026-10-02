// Identity-aware page diffing (§26, §59) — the fix for D3's diff storm.
//
// The bug this replaces: `buildObservation` diffed by **array position**. Insert
// one card at the top of a 200-element list and it reported 200 added and 200
// removed. The model then had to re-read the entire page to work out that one
// thing changed, which defeats progressive escalation and burns the context
// window on a signal.
//
// Here the diff is keyed by **ref identity**. Because the ref registry hands back
// the same ref for the same `backendNodeId` within a page state, an insertion
// produces `added: ["e200"]` and nothing else. That is the whole point of §5.1
// and it is what makes `browser_perceive` at L4 worth calling at all.
//
// `changed` reports *which fields* flipped, so the model learns "the Download
// button became disabled" rather than the useless "something changed".

/**
 * @typedef {object} PageDiff
 * @property {string[]} added
 * @property {string[]} removed
 * @property {{ref: string, fields: string[]}[]} changed
 * @property {boolean} textChanged
 * @property {boolean} navigation
 * @property {boolean} pageTypeChanged
 * @property {string[]} entitiesAdded
 * @property {string[]} entitiesRemoved
 */

/** Fields compared for a "changed" report. A value flip on any of them matters. */
const COMPARED_FIELDS = ["name", "enabled", "visible", "role", "actions", "credential", "confidence"];

/** Whether the bounds moved enough to matter, in CSS pixels. */
const BOUNDS_EPSILON = 1;

/**
 * Diff two page models by ref identity.
 *
 * @param {any | null} prev
 * @param {any | null} next
 * @returns {PageDiff}
 */
export function diffPages(prev, next) {
  /** @type {PageDiff} */
  const empty = {
    added: [],
    removed: [],
    changed: [],
    textChanged: false,
    navigation: false,
    pageTypeChanged: false,
    entitiesAdded: [],
    entitiesRemoved: [],
  };
  if (!next) return empty;

  const prevElements = indexByRef(prev?.interactive);
  const nextElements = indexByRef(next?.interactive);

  const added = [];
  for (const ref of nextElements.keys()) {
    if (!prevElements.has(ref)) added.push(ref);
  }
  const removed = [];
  for (const ref of prevElements.keys()) {
    if (!nextElements.has(ref)) removed.push(ref);
  }

  /** @type {{ref: string, fields: string[]}[]} */
  const changed = [];
  for (const [ref, nextElement] of nextElements) {
    const prevElement = prevElements.get(ref);
    // A ref that did not exist before is `added`, not `changed`: reporting both
    // would double-count and mislead the model into thinking an existing control
    // was modified.
    if (!prevElement) continue;
    /** @type {string[]} */
    const fields = [];
    for (const field of COMPARED_FIELDS) {
      if (!sameValue(prevElement[field], nextElement[field])) fields.push(field);
    }
    if (boundsMoved(prevElement.bounds, nextElement.bounds)) fields.push("bounds");
    if (fields.length) changed.push({ ref, fields });
  }

  const prevEntities = new Set((prev?.entities ?? []).map((/** @type {any} */ e) => e.id));
  const nextEntities = new Set((next?.entities ?? []).map((/** @type {any} */ e) => e.id));

  // A page-state bump means a different document, so the two element sets are
  // not comparable at all: every ref from the old epoch is dead and every ref in
  // the new one is new. Diffing them would report the whole page as
  // added-and-removed — the D3 storm, arrived at by a different route.
  //
  // The page state is the authority here rather than the URL. A same-document
  // history mutation (`pushState`) keeps the URL identical while replacing the
  // document's ref epoch, and a cross-document navigation can reuse a URL.
  const newDocument =
    !!prev &&
    String(prev?.page?.stateId ?? "") !== "" &&
    String(prev?.page?.stateId ?? "") !== String(next?.page?.stateId ?? "");

  if (newDocument) {
    return {
      added: [],
      removed: [],
      changed: [],
      textChanged: false,
      navigation: true,
      pageTypeChanged: String(prev?.page?.type ?? "") !== String(next?.page?.type ?? ""),
      // Entity ids are ordinal-based, so "result_01" exists on both pages while
      // meaning two different things. Reporting them as changed is the same lie
      // in a smaller costume.
      entitiesAdded: [],
      entitiesRemoved: [],
    };
  }

  return {
    added,
    removed,
    changed,
    textChanged: String(prev?.relevantText ?? "") !== String(next?.relevantText ?? ""),
    // A navigation is a different page entirely. Saying so is more useful than
    // reporting a thousand element changes.
    navigation: !!prev && String(prev?.page?.url ?? "") !== String(next?.page?.url ?? ""),
    pageTypeChanged: !!prev && String(prev?.page?.type ?? "") !== String(next?.page?.type ?? ""),
    entitiesAdded: [...nextEntities].filter((id) => !prevEntities.has(id)),
    entitiesRemoved: [...prevEntities].filter((id) => !nextEntities.has(id)),
  };
}

/**
 * Summarise a diff for the model (§26: compact, never a re-dump).
 *
 * Returns counts and a bounded list of names. A model handed 200 element ids
 * learns nothing; a model told "3 results added, 1 download button became
 * disabled" learns exactly what it needs.
 *
 * @param {PageDiff} diff
 * @param {{nameOf?: (ref: string) => string | null, limit?: number}} [options]
 * @returns {string}
 */
export function summarizeForModel(diff, options = {}) {
  const { nameOf, limit = 5 } = options;
  /** @type {string[]} */
  const parts = [];

  if (diff.navigation) parts.push("the page navigated");
  if (diff.pageTypeChanged) parts.push("the page type changed");
  if (diff.added.length) parts.push(`${diff.added.length} new element${plural(diff.added.length)}`);
  if (diff.removed.length) parts.push(`${diff.removed.length} element${plural(diff.removed.length)} removed`);
  if (diff.entitiesAdded.length) parts.push(`${diff.entitiesAdded.length} new result${plural(diff.entitiesAdded.length)}`);
  if (diff.entitiesRemoved.length) {
    parts.push(`${diff.entitiesRemoved.length} result${plural(diff.entitiesRemoved.length)} removed`);
  }
  if (diff.changed.length) {
    const shown = diff.changed.slice(0, limit).map((change) => {
      const name = nameOf?.(change.ref);
      const what = change.fields.join(", ");
      return name ? `${name} (${what})` : `${change.ref} (${what})`;
    });
    const extra = diff.changed.length - shown.length;
    parts.push(
      `changed: ${shown.join("; ")}${extra > 0 ? `; and ${extra} more` : ""}`,
    );
  }
  if (diff.textChanged) parts.push("page text changed");
  if (!parts.length) return "nothing changed";
  return parts.join("; ");
}

/**
 * @param {any[]} elements
 * @returns {Map<string, any>}
 */
function indexByRef(elements) {
  /** @type {Map<string, any>} */
  const index = new Map();
  for (const element of elements ?? []) {
    if (element?.ref) index.set(String(element.ref), element);
  }
  return index;
}

/**
 * @param {any} a
 * @param {any} b
 * @returns {boolean}
 */
function sameValue(a, b) {
  if (Array.isArray(a) || Array.isArray(b)) {
    const left = (Array.isArray(a) ? a : []).map(String).sort();
    const right = (Array.isArray(b) ? b : []).map(String).sort();
    // Sorted, because a list of capabilities is a SET. `["type","clear"]` and
    // `["clear","type"]` describe the same control, and reporting that as a
    // change would teach the model that a re-render happened when nothing the
    // user can see did.
    return left.length === right.length && left.every((value, i) => value === right[i]);
  }
  return String(a ?? "") === String(b ?? "");
}

/**
 * @param {any} before
 * @param {any} after
 * @returns {boolean}
 */
function boundsMoved(before, after) {
  if (!before || !after) return false;
  // Sub-pixel jitter from a scroll or a font load is not a change worth
  // reporting; a control that actually moved is.
  return (
    Math.abs(Number(before.x ?? 0) - Number(after.x ?? 0)) > BOUNDS_EPSILON ||
    Math.abs(Number(before.y ?? 0) - Number(after.y ?? 0)) > BOUNDS_EPSILON ||
    Math.abs(Number(before.width ?? 0) - Number(after.width ?? 0)) > BOUNDS_EPSILON ||
    Math.abs(Number(before.height ?? 0) - Number(after.height ?? 0)) > BOUNDS_EPSILON
  );
}

/**
 * @param {number} n
 * @returns {string}
 */
function plural(n) {
  return n === 1 ? "" : "s";
}
