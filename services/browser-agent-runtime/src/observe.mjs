// Structured observation with budgets, deltas, credential safety and trust tags.
// Pure DOM-shape logic; CDP evaluate is injected so this is unit-testable.
export const MAX_ELEMENTS = 160;
export const MAX_TEXT_CHARS = 6000;
export const MAX_NAME_CHARS = 160;

export function buildObservation({ session, tab, page, url, origin, title, loading, lifecycle, authState, elements, text, prev }) {
  const prevIds = new Set((prev?.elements ?? []).map((e) => e.id));
  const nextIds = new Set(elements.map((e) => e.id));
  const added = elements.filter((e) => !prevIds.has(e.id)).map((e) => e.id);
  const removed = (prev?.elements ?? []).filter((e) => !nextIds.has(e.id)).map((e) => e.id);
  const textChanged = (prev?.relevant_text ?? "") !== text;
  const changed = added.length > 0 || removed.length > 0 || textChanged || prev == null;
  return {
    session_id: session.sessionId,
    surface_id: session.surfaceId,
    page_state_id: page.id,
    active_tab_id: tab.id,
    owner: page.owner,
    url, origin, title,
    loading: !!loading,
    lifecycle,
    auth_state: authState,
    elements,
    relevant_text: text,
    changed_since_previous_state: changed,
    trust: "untrusted-web-content",
    delta: { added, removed, textChanged },
  };
}

export function sanitizeElementId(id) {
  return String(id ?? "").replace(/[^a-zA-Z0-9_-]/g, "");
}

// Page-side scraper source (injected via Runtime.evaluate). Notes:
// - password/otp fields are flagged credential:true and their value is NEVER returned.
// - naming is bounded; text is bounded; refs are stable per observe() call.
export const SCRAPER_SOURCE = `(() => {
  const nodes = [...document.querySelectorAll('a,button,input,textarea,select,[role="button"],[role="link"],[role="textbox"]')].slice(0, ${MAX_ELEMENTS});
  for (const [index, node] of nodes.entries()) node.setAttribute('data-octavius-ref', 'e' + index);
  const isCredential = (node) => {
    const t = (node.getAttribute('type') ?? '').toLowerCase();
    const name = ((node.getAttribute('name') ?? '') + ' ' + (node.getAttribute('id') ?? '') + ' ' + (node.getAttribute('aria-label') ?? '')).toLowerCase();
    return t === 'password' || /otp|one-time|2fa|mfa|verification-code|recovery-code/.test(name);
  };
  return {
    url: location.href, title: document.title, origin: location.origin,
    readyState: document.readyState,
    text: (document.body?.innerText ?? '').replace(/\\s+/g, ' ').trim().slice(0, ${MAX_TEXT_CHARS}),
    hasPasswordField: !!document.querySelector('input[type="password"]'),
    elements: nodes.map((node) => {
      const credential = node.tagName === 'INPUT' && isCredential(node);
      return {
        id: node.getAttribute('data-octavius-ref'),
        role: node.getAttribute('role') ?? node.tagName.toLowerCase(),
        name: (node.getAttribute('aria-label') ?? node.innerText ?? (credential ? '' : node.value) ?? '').replace(/\\s+/g, ' ').trim().slice(0, ${MAX_NAME_CHARS}),
        value: credential ? undefined : ('value' in node ? String(node.value ?? '').slice(0, ${MAX_NAME_CHARS}) : undefined),
        credential: credential || undefined,
        enabled: !node.disabled,
        visible: !!(node.offsetWidth || node.offsetHeight || node.getClientRects().length),
      };
    }),
  };
})()`;

export function detectAuthState({ hasPasswordField, url }) {
  void url;
  if (hasPasswordField) return "required";
  return "unknown";
}
