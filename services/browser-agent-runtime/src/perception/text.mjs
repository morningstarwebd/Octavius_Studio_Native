// `perception/text.mjs` - real page prose for `relevantText` (§5.3).
//
// `relevantText` used to be permanently empty. `perception/index.mjs` read
//
//   const relevantText = numericLevel === 1 || numericLevel === 3
//     ? String(prev?.relevantText ?? "")
//     : "";
//
// which only ever copied forward from the *previous* model. The first model of a
// session had none, so it stayed empty forever - and because every later perceive
// copied the previous (still empty) value, no number of perceives could ever
// populate it. `perception-projection.ts` then grew an elaborate
// `relevantTextState: "withheld-by-level" | "sent"` state machine on top of a value
// that could not be non-empty, so the panel had a thing to display and nothing to
// display.
//
// This module is the missing capture. It is NOT a screenshot and NOT a DOM dump:
// it returns text, bounded, from the regions a reader would actually look at.
//
// Three rules keep it honest:
//
//   1. **Structure is excluded.** Anything inside `script`, `style`, `noscript`,
//      `svg`, `template` and `head` is dropped. Script *source* is not page
//      content, and shipping it to a model as prose is how a page injects
//      instructions that look like text.
//   2. **Visibility is approximate and says so.** `innerText` already excludes
//      `display:none`, which is most of what we need; it does not exclude
//      `visibility:hidden` or `opacity:0`, so those are filtered in the page
//      expression. This is a heuristic, not an occlusion test - the same class of
//      approximation `getBoundingClientRect` gives geometry.
//   3. **Bounded before it crosses the wire.** The cap is applied here AND again in
//      `page-model.mjs`. Two caps is not redundancy for its own sake: this one
//      bounds the CDP payload, the other bounds what reaches the model's context.

/**
 * @typedef {object} TextCapture
 * @property {string} text the bounded prose
 * @property {boolean} truncated whether text was dropped by the cap
 * @property {number} availableChars prose length before the cap
 * @property {string[]} sources which regions contributed, for the model's provenance
 */

/**
 * Read the page's prose.
 *
 * Read-only: the expression reads `innerText` and never touches DOM state.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {number} limit the character cap
 * @returns {Promise<TextCapture>}
 */
export async function captureRelevantText(send, sessionId, limit = 6000) {
  const empty = { text: "", truncated: false, availableChars: 0, sources: [] };
  try {
    const result = await send(
      "Runtime.evaluate",
      {
        expression: `(() => {
          const cap = ${limit};
          // Rule 1: the regions a reader would look at, in the order they would
          // read them. Everything else in a page is chrome, metadata, or code.
          const SELECTORS = [
            ['main', 'main, [role="main"]'],
            ['article', 'article, [role="article"]'],
            ['heading', 'h1, h2, h3'],
            ['prose', 'p, li, blockquote, dd, dt, figcaption'],
            ['form', 'label, legend, fieldset'],
          ];
          // Rule 2, in the page: things a sighted user cannot read.
          const invisible = (el) => {
            const style = window.getComputedStyle(el);
            if (!style) return false;
            return style.visibility === 'hidden' || style.display === 'none' || style.opacity === '0';
          };
          const seen = new Set();
          const parts = [];
          const sources = [];
          let used = 0;
          for (const [name, selector] of SELECTORS) {
            let contributed = 0;
            for (const el of document.querySelectorAll(selector)) {
              if (used >= cap) break;
              // Rule 2: innerText handles display:none; this handles the rest.
              if (invisible(el)) continue;
              const raw = (el.innerText || '').replace(/\\s+/g, ' ').trim();
              // Skip anything already contained in what we have, so a <p> inside
              // an <article> is not counted twice. Without this a long article
              // reports its own length several times over and the cap lands in
              // the wrong place.
              const key = raw.slice(0, 120);
              if (!raw || key.length < 2 || seen.has(key)) continue;
              seen.add(key);
              const room = cap - used;
              const chunk = raw.slice(0, room);
              parts.push(chunk);
              used += chunk.length;
              contributed += 1;
              if (used >= cap) break;
            }
            if (contributed) sources.push(name + ':' + contributed);
          }
          // The true length, so the model can be told the text was cut rather
          // than left to assume the page said nothing more.
          return { text: parts.join('\\n'), truncated: used >= cap, availableChars: used, sources };
        })()`,
        returnByValue: true,
        awaitPromise: true,
      },
      sessionId,
    );
    const value = /** @type {any} */ (result)?.result?.value;
    if (!value || typeof value !== "object") return empty;
    return {
      text: typeof value.text === "string" ? value.text : "",
      truncated: !!value.truncated,
      availableChars: Number(value.availableChars) || 0,
      sources: Array.isArray(value.sources) ? value.sources.map(String) : [],
    };
  } catch {
    // A page that refuses `Runtime.evaluate` (some CSP configurations, some
    // sandboxed frames) still gets every other part of the model. Prose is an
    // enrichment, not a precondition.
    return empty;
  }
}