// Authentication detection — the real five-state version (§66, §67).
//
// `observe.mjs` could only ever return `required` or `unknown` (D12). That is
// not enough to build anything on, because the agent needs to distinguish four
// situations that demand *different* behaviour:
//
//   * `none`            — nothing to do, keep going
//   * `required`        — a human must type a credential into real Chromium
//   * `authenticated`   — the session already has an identity; proceed
//   * `captcha_required`— a human must prove they are not a bot
//   * `unknown`         — genuinely undecidable from structure alone
//
// The last one is the honest answer and the one today's code never gives.
//
// ## Every state carries `signals`
//
// The decision is auditable. When the agent stops and says "sign-in required",
// the model can see *which* rule fired, so a misclassification is diagnosable
// rather than mysterious. An auth heuristic that cannot explain itself cannot be
// debugged, and auth is the single most failure-prone area of a browser agent.

/**
 * @typedef {"none" | "required" | "authenticated" | "captcha_required" | "unknown"} AuthState
 */

/** Third-party challenge providers, matched on src/href. */
const CAPTCHA_HOSTS = /(?:recaptcha|hcaptcha|turnstile|challenges\.cloudflare|arkoselabs|funcaptcha|geetest)/i;

/** Widget ids/classes those providers use. */
const CAPTCHA_MARKERS = /(?:g-?recaptcha|recaptcha|h-?captcha|cf-turnstile|cf_chl|challenge-form|turnstile)/i;

/** Buttons and links that only exist on a logged-in surface. */
const SIGNED_IN_LABELS = /(?:sign\s?out|log\s?out|my\s+account|your\s+account|my\s+profile|account\s+settings|dashboard)/i;

/** URL shapes that are sign-in surfaces even with no password field. */
const AUTH_PATHS = /\/(?:login|signin|sign-in|auth|authenticate|session|accounts\/sign_in|password)(?:[/?#]|$)/i;

/** URL shapes that only a signed-in session can reach. */
const ACCOUNT_PATHS = /\/(?:account|profile|dashboard|settings)(?:[/?#]|$)/i;

/**
 * Detect a CAPTCHA / bot challenge.
 *
 * @param {{axTree?: any[], dom?: any}} input
 * @returns {{present: boolean, signals: string[]}}
 */
export function detectCaptcha({ axTree, dom } = {}) {
  /** @type {string[]} */
  const signals = [];

  for (const node of axTree ?? []) {
    const name = String(node?.name ?? "");
    if (CAPTCHA_MARKERS.test(name)) {
      signals.push(`ax-name:${name.slice(0, 40)}`);
    }
    if (String(node?.role ?? "").toLowerCase() === "iframe" && CAPTCHA_MARKERS.test(name)) {
      signals.push("ax-iframe-challenge");
    }
  }
  for (const value of dom?.iframeSrcs ?? []) {
    if (CAPTCHA_HOSTS.test(String(value))) signals.push(`dom-iframe-src:${String(value).slice(0, 40)}`);
  }
  if (dom?.hasRecaptchaScript) signals.push("dom:recaptcha-script");

  return { present: signals.length > 0, signals };
}

/**
 * Classify the page's authentication state.
 *
 * @param {{axTree?: any[], dom?: any, url?: string, elements?: any[]}} input
 * @returns {{state: AuthState, signals: string[]}}
 */
export function detectAuth({ axTree, dom, url, elements } = {}) {
  /** @type {string[]} */
  const signals = [];
  const href = String(url ?? "");

  // --- captcha first ----------------------------------------------------
  // A challenge is the most urgent state: no amount of credential work gets
  // past it, so reporting `required` would send the agent down the wrong path.
  const captcha = detectCaptcha({ axTree, dom });
  if (captcha.present) {
    return { state: "captcha_required", signals: captcha.signals };
  }

  // --- a credential field is required -----------------------------------
  const credentialElements = (elements ?? []).filter((e) => e?.credential && e.credential !== "none");
  if (credentialElements.length) {
    const kinds = [...new Set(credentialElements.map((e) => e.credential))].sort();
    signals.push(`credential-fields:${kinds.join(",")}`);
    return { state: "required", signals };
  }
  // A password box that survived into the AX tree but not into `elements` is
  // still a signal; it just means geometry dropped it.
  for (const node of axTree ?? []) {
    if (String(node?.role ?? "").toLowerCase() === "securetextfield") {
      signals.push("ax:SecureTextField");
      return { state: "required", signals };
    }
  }

  // --- signed-in signals ------------------------------------------------
  for (const node of axTree ?? []) {
    const role = String(node?.role ?? "").toLowerCase();
    if (role !== "button" && role !== "link" && role !== "menuitem") continue;
    const name = String(node?.name ?? "");
    if (SIGNED_IN_LABELS.test(name)) {
      signals.push(`signed-in-control:${name.slice(0, 30)}`);
      return { state: "authenticated", signals };
    }
  }

  // --- URL evidence -----------------------------------------------------
  if (AUTH_PATHS.test(href)) {
    signals.push("url:auth-path");
    return { state: "required", signals };
  }
  if (ACCOUNT_PATHS.test(href)) {
    // An account page with no credential field and no sign-out control is the
    // strongest "already signed in" evidence available without asking the
    // server. It is still inference, so the signals say so.
    signals.push("url:account-path-without-credential-field");
    return { state: "authenticated", signals };
  }

  // --- an explicit authenticated marker, if the page set one ------------
  if (dom?.authenticatedMarker) {
    signals.push("dom:authenticated-marker");
    return { state: "authenticated", signals };
  }

  if (signals.length) return { state: "unknown", signals };
  // Nothing suggested authentication either way. That is a real answer — most
  // pages are not login pages — and it lets the agent keep working instead of
  // re-asking the user about a page that never needed them.
  return { state: "none", signals: ["no-auth-signal"] };
}
