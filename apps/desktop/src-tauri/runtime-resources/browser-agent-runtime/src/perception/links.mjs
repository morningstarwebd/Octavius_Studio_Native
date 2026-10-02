// `perception/links.mjs` - bounded, per-tab, iframe-aware link extraction (C23).
//
// The `{text, href, context}` shape is **FROZEN**. `search.rs:50-54` parses it
// and `research-extraction-contract.test.ts:85-91` pins it, so this module moves
// the code without changing a byte of the contract. The one thing that changes
// is *where* it runs from: it is per-tab and it descends into same-origin frames,
// which the old inline version did not.
//
// Why iframes matter concretely: a great many search results, maps and booking
// widgets render inside an iframe. A link sweep that only walks the top document
// reports a page as having no results when it has two hundred, and the model
// concludes the query failed.
//
// Cross-origin frames are NOT guessed at. Reaching into one is not possible from
// the page's own script anyway, and attempting it is how a tool ends up reading
// a frame it has no business reading. They are counted and reported as skipped,
// never silently omitted.

/** §5.4: the cap. A link sweep that returns 4000 links is a denial of service. */
export const MAX_LINKS = 80;

/** Per-field caps, matching the frozen contract. */
const MAX_TEXT = 200;
const MAX_CONTEXT = 400;

/** How deep to descend into nested same-origin frames. */
const MAX_FRAME_DEPTH = 3;

/**
 * @typedef {object} PageLink
 * @property {string} text
 * @property {string} href
 * @property {string} context
 * @property {string} [frameId] which frame it came from; absent for the top document
 */

/**
 * @typedef {object} LinkResult
 * @property {PageLink[]} links
 * @property {{framesVisited: number, framesSkipped: number, total: number, truncated: boolean}} meta
 */

/**
 * The page-side collector.
 *
 * Exported as a string so the frozen behaviour can be asserted directly, and so
 * Phase 6 can move it behind a CDP-only implementation without touching callers.
 *
 * @param {{maxLinks?: number, maxDepth?: number}} [options]
 * @returns {string}
 */
export function linksSource({ maxLinks = MAX_LINKS, maxDepth = MAX_FRAME_DEPTH } = {}) {
  return `(() => {
    const out = [];
    const stats = { framesVisited: 0, framesSkipped: 0, total: 0, truncated: false };
    const seen = new Set();

    const walk = (doc, depth, frameId) => {
      stats.framesVisited += 1;
      let anchors = [];
      try {
        anchors = [...doc.querySelectorAll('a[href]')];
      } catch {
        return;
      }
      for (const a of anchors) {
        if (out.length >= ${maxLinks}) { stats.truncated = true; return; }
        let href = '';
        let text = '';
        try {
          href = a.href || '';
          text = (a.innerText || a.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, ${MAX_TEXT});
        } catch { continue; }
        if (!href || !text) continue;
        // The same href can appear in the top document and in a frame; a
        // duplicate would inflate the count the model reasons about.
        const key = frameId + '|' + href + '|' + text;
        if (seen.has(key)) continue;
        seen.add(key);

        let context = '';
        try {
          const block = a.closest('div,li,article,section');
          context = ((block ? block.innerText : text) || '').replace(/\\s+/g, ' ').trim().slice(0, ${MAX_CONTEXT});
        } catch { context = text.slice(0, ${MAX_CONTEXT}); }

        const entry = { text, href, context };
        if (frameId) entry.frameId = frameId;
        out.push(entry);
      }

      if (depth >= ${maxDepth}) return;
      // Descend into same-origin frames only. A cross-origin frame is counted
      // and left alone.
      let frames = [];
      try { frames = [...doc.querySelectorAll('iframe,frame')]; } catch { return; }
      for (const frame of frames) {
        let inner = null;
        try { inner = frame.contentDocument; } catch { inner = null; }
        if (!inner) { stats.framesSkipped += 1; continue; }
        try { walk(inner, depth + 1, frame.name || frame.id || ('frame-' + depth)); }
        catch { stats.framesSkipped += 1; }
      }
    };

    walk(document, 0, '');
    stats.total = out.length;
    return { links: out, stats };
  })()`;
}

/**
 * Capture links from one tab.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {{maxLinks?: number, maxDepth?: number}} [options]
 * @returns {Promise<LinkResult>}
 */
export async function captureLinks(send, sessionId, options = {}) {
  const empty = { links: [], meta: { framesVisited: 0, framesSkipped: 0, total: 0, truncated: false } };
  try {
    const result = await send(
      "Runtime.evaluate",
      {
        expression: linksSource(options),
        returnByValue: true,
        awaitPromise: true,
      },
      sessionId,
    );
    const value = result?.result?.value;
    if (!value || typeof value !== "object") return empty;
    return {
      // Only entries that are actually links. A malformed page-side result
      // carrying junk must not become a list of blank "links" that the model then
      // reasons about as if they were real.
      links: Array.isArray(value.links)
        ? value.links.filter(
            (/** @type {any} */ link) =>
              link && typeof link === "object" && typeof link.href === "string" && link.href !== "",
          )
        : [],
      meta: {
        framesVisited: Number(value.stats?.framesVisited ?? 0),
        framesSkipped: Number(value.stats?.framesSkipped ?? 0),
        total: Number(value.stats?.total ?? 0),
        truncated: value.stats?.truncated === true,
      },
    };
  } catch {
    // Link extraction is an optimization. A page that refuses the evaluate still
    // gets a full L2 perception.
    return empty;
  }
}

/**
 * The flat array, for the frozen wire shape.
 *
 * `search.rs` wants an array, not an object, so the metadata is returned
 * separately rather than smuggled into the array.
 *
 * @param {LinkResult} result
 * @returns {PageLink[]}
 */
export function toFrozenShape(result) {
  // Only the three frozen fields cross this boundary. `frameId` stays internal.
  return (result?.links ?? []).map((link) => ({
    text: String(link?.text ?? ""),
    href: String(link?.href ?? ""),
    context: String(link?.context ?? ""),
  }));
}
