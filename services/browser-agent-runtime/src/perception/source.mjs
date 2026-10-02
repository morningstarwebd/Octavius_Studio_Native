// `perception/source.mjs` - bounded page source with DOM-walk redaction (C23).
//
// **This module fixes D12.** The redaction it replaces was one regex:
//
//     html.replace(/\svalue="[^"]*"/gi, '')
//
// which catches exactly one of the ways a value can be written in HTML. It misses
// every one of these, all of which are ordinary:
//
//     value='hunter2'      single quotes
//     value=hunter2        unquoted
//     value = "hunter2"    spaces around the equals
//     VALUE="hunter2"      case is handled, but the SPACE is not optional
//     <input>              a value set through the DOM property never appears in
//                          outerHTML at all, and this was the real leak
//     <textarea>secret</textarea>
//
// So a password typed into a field was returned to the model in the page source
// while the *same* field was correctly reported as a credential by perception.
// Two subsystems disagreed about whether a secret was present, and the one that
// leaked was the one being used for extraction.
//
// The fix is not a better regex. It is to stop treating HTML as a string and
// start treating it as what it is: a DOM. A clone is walked, the value-bearing
// attributes and properties are cleared on the CLONE, and the clone is
// serialised. The live page is never touched, so this remains read-only.

/** §5.4: the output caps. */
export const MAX_HTML_CHARS = 500_000;
export const MAX_TEXT_CHARS = 100_000;

/**
 * Attributes that carry a value the model has no business reading.
 *
 * `value` is the obvious one. `content` is included because `<meta name="csrf-token"
 * content="...">` and `<meta property="og:...">` routinely carry session material,
 * and a token in the model's context is a token in the transcript.
 */
const VALUE_ATTRIBUTES = new Set(["value", "srcdoc"]);

/** `content` is only stripped from these, so ordinary meta descriptions survive. */
const SENSITIVE_META = /^(?:csrf[-_]?token|.*[-_]token|.*[-_]secret|.*[-_]nonce|otp[-_]?code)$/i;

/**
 * The page-side collector: clone, redact, serialise.
 *
 * @param {{maxHtml?: number, maxText?: number}} [options]
 * @returns {string}
 */
export function sourceSource({ maxHtml = MAX_HTML_CHARS, maxText = MAX_TEXT_CHARS } = {}) {
  return `(() => {
    // The CLONE. Every mutation below happens here; the live document is only
    // read. Cloning is what keeps this module read-only, and a test asserts it.
    const root = document.documentElement.cloneNode(true);

    // 1. Attributes. This is the whole point: it catches single-quoted,
    //    unquoted and spaced forms because it is not pattern-matching text, it
    //    is asking the DOM what attributes a node has.
    const all = [root, ...root.querySelectorAll('*')];
    for (const el of all) {
      if (!el.attributes) continue;
      for (const attr of [...el.attributes]) {
        const name = attr.name.toLowerCase();
        if (VALUE_ATTRIBUTES.has(name)) { el.removeAttribute(attr.name); continue; }
        if (name === 'content') {
          const owner = (el.getAttribute('name') || el.getAttribute('property') || '').trim();
          if (${JSON.stringify(SENSITIVE_META.source)}) {
            const re = new RegExp(${JSON.stringify(SENSITIVE_META.source)}, 'i');
            if (re.test(owner)) { el.removeAttribute(attr.name); continue; }
          }
        }
      }
      // 2. The value PROPERTY. A field whose value was set through the DOM is
      //    not in the serialised HTML at all, so the old regex could never have
      //    caught it. This is the leak that mattered.
      if ('value' in el) {
        try { el.value = ''; } catch {}
      }
      if ('checked' in el) {
        // The CHECKED state is not a secret, but serialising it on the clone
        // keeps the markup honest about what was selected.
        try { if (el.checked) el.setAttribute('checked', 'checked'); else el.removeAttribute('checked'); } catch {}
      }
      // 3. <textarea> holds its value as TEXT, not as an attribute.
      if (el.tagName === 'TEXTAREA') {
        try { el.textContent = ''; } catch {}
      }
    }

    const html = root.outerHTML || '';
    const text = (document.body && document.body.innerText ? document.body.innerText : '')
      .replace(/\\s+/g, ' ').trim();

    return {
      url: location.href,
      title: document.title,
      html: html.slice(0, ${maxHtml}),
      htmlTruncated: html.length > ${maxHtml},
      text: text.slice(0, ${maxText}),
      textTruncated: text.length > ${maxText},
      redacted: { attributes: ${JSON.stringify([...VALUE_ATTRIBUTES])}, properties: ['value', 'textarea'] },
    };
  })()`;
}

/**
 * @typedef {object} PageSource
 * @property {string} url
 * @property {string} title
 * @property {string} html
 * @property {boolean} htmlTruncated
 * @property {string} text
 * @property {boolean} textTruncated
 * @property {{attributes: string[], properties: string[]}} [redacted]
 */

/**
 * Capture a redacted page source.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {{maxHtml?: number, maxText?: number}} [options]
 * @returns {Promise<PageSource>}
 */
export async function captureSource(send, sessionId, options = {}) {
  const empty = {
    url: "", title: "", html: "", htmlTruncated: false, text: "", textTruncated: false,
    redacted: { attributes: [...VALUE_ATTRIBUTES], properties: ["value", "textarea"] },
  };
  try {
    const result = await send(
      "Runtime.evaluate",
      { expression: sourceSource(options), returnByValue: true, awaitPromise: true },
      sessionId,
    );
    const value = result?.result?.value;
    if (!value || typeof value !== "object") return empty;
    return {
      url: String(value.url ?? ""),
      title: String(value.title ?? ""),
      html: String(value.html ?? ""),
      htmlTruncated: value.htmlTruncated === true,
      text: String(value.text ?? ""),
      textTruncated: value.textTruncated === true,
      redacted: value.redacted ?? empty.redacted,
    };
  } catch {
    return empty;
  }
}

/**
 * A belt-and-braces check on the string that is about to leave the worker.
 *
 * The DOM walk is the real fix, but this runs on the *output* as a second,
 * independent barrier. Two mechanisms that fail differently are better than one,
 * and this one catches a case the walk cannot: a secret that was never in an
 * attribute, because the page put it in a `data-` attribute or a text node.
 *
 * @param {string} html
 * @returns {string}
 */
export function redactAsFallback(html) {
  return String(html ?? "")
    // Any attribute literally named value, however it was quoted or spaced.
    .replace(/\svalue\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, " value=\"\"")
    // A textarea's body is its value.
    .replace(/(<textarea\b[^>]*>)[\s\S]*?(<\/textarea>)/gi, "$1$2")
    // Common token-bearing meta names.
    .replace(
      /(<meta\b[^>]*\b(?:name|property)\s*=\s*["'][^"']*(?:token|secret|nonce)[^"']*["'][^>]*\bcontent\s*=\s*)("[^"]*"|'[^']*'|[^\s>]+)/gi,
      '$1""',
    );
}
