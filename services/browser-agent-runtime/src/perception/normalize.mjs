// Semantic normalization — turning AX + DOM + geometry into one element shape.
//
// Three sources describe the same node, and each is wrong in a different way:
//
//   * the AX tree knows the *role and name* but not always the destination;
//   * the DOM knows the *attributes* but not what they mean;
//   * geometry knows *where* but says nothing about what.
//
// `<button>`, `<a href>`, and `<div role="button" tabindex="0">` must all arrive
// as `role: "button", actions: ["click"]`, or the model has to know HTML.
//
// The security-critical part of this file is the credential classifier. It is a
// deliberate **superset** of what `observe.mjs` checked, which only looked at
// `type === "password"` or a narrow name regex (D12). A one-time-code field is
// just as sensitive as a password, and a field labelled "CVV" is a card secret.
// §102 is satisfied by construction here: for any credential class other than
// `none`, the name is reduced to the category and the value is never emitted at
// all — not redacted, *absent* from the object.

/**
 * @typedef {"password"|"otp"|"mfa"|"card"|"cvc"|"none"} CredentialClass
 */

/** AX role → the role the model sees. ~60 entries, covering what pages use. */
export const AX_ROLE_MAP = /** @type {Record<string, string>} */ ({
  button: "button",
  link: "link",
  checkbox: "checkbox",
  radio: "radio",
  textbox: "textbox",
  searchbox: "searchbox",
  combobox: "combobox",
  listbox: "listbox",
  option: "option",
  menuitem: "menuitem",
  menuitemcheckbox: "menuitemcheckbox",
  menuitemradio: "menuitemradio",
  tab: "tab",
  switch: "switch",
  slider: "slider",
  spinbutton: "spinbutton",
  heading: "heading",
  paragraph: "paragraph",
  list: "list",
  listitem: "listitem",
  table: "table",
  row: "row",
  cell: "cell",
  columnheader: "columnheader",
  rowheader: "rowheader",
  grid: "grid",
  gridcell: "gridcell",
  image: "image",
  img: "image",
  figure: "figure",
  video: "video",
  audio: "audio",
  banner: "banner",
  navigation: "navigation",
  main: "main",
  complementary: "complementary",
  contentinfo: "contentinfo",
  form: "form",
  search: "search",
  region: "region",
  article: "article",
  document: "document",
  dialog: "dialog",
  alertdialog: "dialog",
  alert: "alert",
  status: "status",
  log: "log",
  progressbar: "progressbar",
  toolbar: "toolbar",
  tooltip: "tooltip",
  separator: "separator",
  tablist: "tablist",
  tabpanel: "tabpanel",
  tree: "tree",
  treeitem: "treeitem",
  group: "group",
  generic: "generic",
  none: "none",
  presentation: "none",
  // Chromium's own role for a password input. A field with this role is a
  // credential even if every attribute is absent.
  SecureTextField: "textbox",
  // Text inside a control is not actionable on its own.
  StaticText: "text",
  InlineTextBox: "textbox",
  LineBreak: "none",
});

/** Role → the actions the model may take on it. */
export const ACTION_BY_ROLE = /** @type {Record<string, string[]>} */ ({
  button: ["click"],
  link: ["click"],
  checkbox: ["check", "uncheck"],
  radio: ["select"],
  textbox: ["type", "clear"],
  searchbox: ["type", "clear"],
  combobox: ["select", "type"],
  listbox: ["select"],
  option: ["click"],
  menuitem: ["click"],
  menuitemcheckbox: ["check", "uncheck"],
  menuitemradio: ["select"],
  tab: ["click"],
  switch: ["check", "uncheck"],
  slider: ["set"],
  spinbutton: ["type"],
  text: [],
  heading: [],
  image: [],
});

/**
 * Attributes that mark a field as credential-bearing regardless of its label.
 * `autocomplete` is the standards body's own declaration of intent, so it is
 * trusted before any heuristic.
 */

/**
 * Autocomplete tokens, most specific first.
 *
 * `cc-csc` is listed as an exact token because it cannot be reached by prefix:
 * it starts with `cc-`, so a `cc-` prefix check would classify a card security
 * code as a generic card field. The distinction matters — a CVV is a secret, a
 * card number is only sensitive data.
 */
const CREDENTIAL_AUTOCOMPLETE = new Map([
  ["current-password", "password"],
  ["new-password", "password"],
  ["one-time-code", "otp"],
  ["cc-csc", "cvc"],
  ["otp", "otp"],
]);

/** Prefixes, checked only after the exact tokens above. */
const CREDENTIAL_AUTOCOMPLETE_PREFIX = [
  ["csc-", "cvc"],
  ["cc-", "card"],
  ["transaction-", "card"],
];

/**
 * Label heuristics, applied in order so the most specific wins.
 * Each entry is `[pattern, class]`.
 */
/** @type {Array<[RegExp, CredentialClass]>} */
const CREDENTIAL_PATTERNS = [
  [/\botp\b|one[\s-]?time|2fa|mfa|verification[\s-]?code|confirmation[\s-]?code|security[\s-]?code|auth[\s-]?code/i, "otp"],
  [/recovery[\s-]?code|backup[\s-]?code/i, "mfa"],
  [/\bcvv\b|\bcvc\b|security[\s-]?number|card[\s-]?security/i, "cvc"],
  [/card[\s-]?(number|no|num)|credit[\s-]?card|expiry|expiration|\bexp\b|\bcvc\b/i, "card"],
  [/\bpass(word|wd|phrase)?\b|\bpwd\b/i, "password"],
];

/**
 * Every string that might identify a credential field: the accessible name, the
 * DOM `name`, the `id`, the `aria-label`, and the placeholder.
 *
 * @param {any} axNode
 * @param {any} domAttrs
 * @returns {string}
 */
function identityBlob(axNode, domAttrs) {
  return [
    axNode?.name,
    domAttrs?.name,
    domAttrs?.id,
    domAttrs?.ariaLabel,
    domAttrs?.alt,
    domAttrs?.title,
    domAttrs?.data?.placeholder,
  ]
    .filter(Boolean)
    .join(" ");
}

/**
 * Classify a field as a credential, or not.
 *
 * Order matters and is deliberate: `autocomplete` beats the label heuristics,
 * and the heuristics are ordered most-specific-first, so "card security code"
 * classifies as `cvc` rather than falling through to the generic `card` rule.
 *
 * @param {any} axNode
 * @param {any} [domAttrs]
 * @returns {CredentialClass}
 */
export function classifyCredential(axNode, domAttrs) {
  // 1. The AX role alone is conclusive: Chromium assigns SecureTextField to a
  //    password input regardless of its attributes.
  if (String(axNode?.role ?? "").toLowerCase() === "securetextfield") return "password";
  if (domAttrs?.isPasswordField || String(domAttrs?.type ?? "").toLowerCase() === "password") {
    return "password";
  }

  // 2. `autocomplete` is the page declaring what the field is.
  const autocomplete = String(domAttrs?.autocomplete ?? "").toLowerCase();
  if (autocomplete) {
    const exact = CREDENTIAL_AUTOCOMPLETE.get(autocomplete);
    if (exact) return /** @type {CredentialClass} */ (exact);
    for (const [prefix, klass] of CREDENTIAL_AUTOCOMPLETE_PREFIX) {
      if (autocomplete.startsWith(prefix)) return /** @type {CredentialClass} */ (klass);
    }
  }

  // 3. `type` on a text-ish input.
  const type = String(domAttrs?.type ?? "").toLowerCase();
  if (type === "tel" && /otp|code/i.test(identityBlob(axNode, domAttrs))) return "otp";

  // 4. Label heuristics, most specific first.
  const blob = identityBlob(axNode, domAttrs);
  if (blob) {
    for (const [pattern, klass] of CREDENTIAL_PATTERNS) {
      if (pattern.test(blob)) return /** @type {CredentialClass} */ (klass);
    }
  }
  return "none";
}

/**
 * Whether a field must be treated as a credential.
 *
 * A thin alias over [`classifyCredential`] that reads better at call sites where
 * only the boolean matters.
 *
 * @param {any} axNode
 * @param {any} [domAttrs]
 * @returns {boolean}
 */
export function isCredential(axNode, domAttrs) {
  return classifyCredential(axNode, domAttrs) !== "none";
}

/**
 * Derive the actions the model may take on an element.
 *
 * `computeActions` is where a "click" becomes the full §5.5 surface: a checkbox
 * is `check`/`uncheck`, a slider is `set`, a select is `select`, and a `<select>`
 * is *also* allowed a `type` so a React-controlled combobox can be filled by
 * typing.
 *
 * @param {string} role the normalized role
 * @param {any} [domAttrs]
 * @param {Record<string, any>} [axProps]
 * @returns {string[]}
 */
export function computeActions(role, domAttrs, axProps) {
  /** @type {string[]} */
  const actions = [];
  const push = (/** @type {string} */ action) => {
    if (!actions.includes(action)) actions.push(action);
  };
  for (const action of /** @type {Record<string, string[]>} */ (ACTION_BY_ROLE)[role] ?? []) push(action);

  if (role === "link" && domAttrs?.hasDownload) push("download");
  // A disabled control reports its intent but refuses every action, so the model
  // learns "the Download button is disabled" from the diff rather than from a
  // failed click (§89 evidence-based verification).
  if (axProps?.disabled === true) return [];
  return actions;
}

/**
 * Normalize one element from the three sources into the model-facing shape.
 *
 * @param {any} axNode
 * @param {any} [domAttrs]
 * @param {any} [box]
 * @param {string} [frameId]
 * @param {{childBackendNodeIds?: number[], childRoles?: string[]}} [context]
 * @returns {{
 *   backendNodeId: number, role: string, name: string | null, value: string | null,
 *   credential: CredentialClass, actions: string[], enabled: boolean, visible: boolean,
 *   confidence: "high" | "medium" | "low", bounds: any | null, frameId: string | undefined,
 *   parentId: string | null, childBackendNodeIds: number[], childRoles: string[],
 * }}
 */
export function normalizeElement(axNode, domAttrs, box, frameId, context) {
  const axRole = String(axNode?.role ?? "").toLowerCase();
  // The AX tree reports `generic` for anything it cannot classify, which is most
  // `<div role="button">` in the wild. An explicit `role=` attribute is the page
  // telling us what it is, so it must win over a non-answer from the AX tree —
  // otherwise every ARIA-correct div-button arrives as an unlabelled generic and
  // the model cannot click it (§18).
  const axMapped = /** @type {Record<string, string>} */ (AX_ROLE_MAP)[axRole];
  const axIsPlaceholder = !axMapped || axMapped === "generic" || axMapped === "none";
  const role = (axIsPlaceholder ? domAttrs?.role : undefined) ?? axMapped ?? "generic";
  const axProps = axNode?.properties ?? {};
  const credential = classifyCredential(axNode, domAttrs);

  // §102: for a credential, the name is reduced to the class and the value is
  // omitted from the object entirely. A redacted value would still be a value.
  const rawName = domAttrs?.ariaLabel ?? axNode?.name ?? domAttrs?.alt ?? null;
  const name = credential !== "none" ? `${credential} field` : rawName ? String(rawName) : null;
  const value = credential !== "none" ? null : readValue(axNode, domAttrs);

  // A cross-origin iframe's contents are not in the AX tree; the page shows a
  // `WEBAREA` instead. Reporting that honestly at low confidence is §56 —
  // guessing at coordinates inside a frame we cannot read is how a click lands
  // somewhere the model never described.
  const isOpaque = role === "generic" && !axRole;
  /** @type {"high" | "medium" | "low"} */
  let confidence = "high";
  if (isOpaque) confidence = "low";
  else if (box?.oversized) confidence = "low";
  else if (box && !box.visible) confidence = "medium";

  return {
    backendNodeId: Number(axNode?.backendDOMNodeId),
    role,
    name,
    value,
    credential,
    actions: computeActions(role, domAttrs, axProps),
    enabled: axProps?.disabled !== true && axProps?.hidden !== true,
    // An element with no box is not visible. Reporting it as visible-but-unplaced
    // invites a click at a coordinate that means nothing.
    visible: box ? box.visible : false,
    confidence,
    bounds: box
      ? { x: box.x, y: box.y, width: box.width, height: box.height, centerX: box.centerX, centerY: box.centerY }
      : null,
    frameId: frameId ?? domAttrs?.frameId ?? axNode?.frameId,
    // Structural links, resolved by `normalizeElements` once the whole batch is
    // known. `detectCards` groups repeated siblings by `(parentId, childRoles)`
    // to find the "twenty identical result cards" pattern, so an element that
    // cannot say who its parent is or what it contains is invisible to it.
    parentId: axNode?.parentId ?? null,
    childBackendNodeIds: context?.childBackendNodeIds ?? [],
    childRoles: context?.childRoles ?? [],
  };
}

/**
 * @param {any} axNode
 * @param {any} [domAttrs]
 * @returns {string | null}
 */
function readValue(axNode, domAttrs) {
  const candidate = axNode?.value ?? domAttrs?.data?.value;
  if (candidate === undefined || candidate === null || candidate === "") return null;
  return String(candidate);
}

/**
 * Normalize a batch, dropping elements with no DOM node behind them.
 *
 * @param {any[]} axNodes
 * @param {Map<number, any>} [domById]
 * @param {Map<number, any>} [geometryById]
 * @param {{requireVisible?: boolean}} [options]
 * @returns {any[]}
 */
export function normalizeElements(axNodes, domById, geometryById, options = {}) {
  const { requireVisible = true } = options;
  const all = Array.isArray(axNodes) ? axNodes : [];

  // Two lookups, built once, so each element can report its parent and its
  // children. AX `childIds` are AX node ids, not DOM backend ids, so resolving
  // them needs a map either way — and without it the repeated-sibling card
  // pattern is undetectable in the real pipeline even though every unit test
  // passes, because the fixtures carry these fields by hand.
  /** @type {Map<string, number>} */
  const backendIdByAxId = new Map();
  /** @type {Map<string, string>} */
  const roleByAxId = new Map();
  for (const node of all) {
    if (!node || typeof node.nodeId !== "string") continue;
    const backend = Number(node.backendDOMNodeId);
    if (Number.isFinite(backend)) backendIdByAxId.set(node.nodeId, backend);
    roleByAxId.set(node.nodeId, String(node.role ?? "").toLowerCase());
  }

  /** @type {any[]} */
  const out = [];
  for (const axNode of all) {
    const backendNodeId = Number(axNode?.backendDOMNodeId);
    if (!Number.isFinite(backendNodeId)) continue;
    const box = geometryById?.get(backendNodeId);
    // An element with no geometry is either hidden or gone. Either way there is
    // no point to actuate, and including it inflates the element count.
    if (requireVisible && !box) continue;

    /** @type {number[]} */
    const childBackendNodeIds = [];
    /** @type {string[]} */
    const childRoles = [];
    for (const childId of Array.isArray(axNode?.childIds) ? axNode.childIds : []) {
      const childBackend = backendIdByAxId.get(String(childId));
      if (childBackend !== undefined) childBackendNodeIds.push(childBackend);
      const childRole = roleByAxId.get(String(childId));
      if (childRole) childRoles.push(childRole);
    }

    out.push(
      normalizeElement(axNode, domById?.get(backendNodeId), box, axNode?.frameId, {
        childBackendNodeIds,
        childRoles,
      }),
    );
  }
  return out;
}
