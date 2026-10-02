// A dependency-free static server for the E2E fixture site.
//
// ## Why the test harness may use `node:http` when the worker may not
//
// The C43 contract asserts that `perception/`, `actions/` and `session/` reach no
// network. That rule is about the *product*: perception reads a page, it does not
// go and fetch things, and a research loop that could call out would not be
// deterministic.
//
// A test fixture is not the product. It has to serve pages from somewhere, and
// `file://` will not do: the real browser path is exercised over a real origin,
// and `assertTopLevelUrl` only permits public HTTPS plus loopback, so a
// `file://` fixture would test a code path no user ever takes. Serving over
// `127.0.0.1` is the same shape as production without needing a network.
//
// ## Loopback, and nothing else
//
// Bound to 127.0.0.1 explicitly rather than 0.0.0.0. A fixture server that
// answers on every interface is a real exposure - it serves pages designed to
// look like a login form to whatever else is on the network.

import { createReadStream, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize, resolve, sep } from "node:path";

/** @type {Record<string, string>} */
const TYPES = {
	".html": "text/html; charset=utf-8",
	".js": "text/javascript; charset=utf-8",
	".css": "text/css; charset=utf-8",
	".json": "application/json; charset=utf-8",
	".svg": "image/svg+xml",
	".txt": "text/plain; charset=utf-8",
};

/**
 * Start the fixture server on an ephemeral port.
 *
 * @param {string} root absolute path to `test/fixtures/site`
 * @returns {Promise<{origin: string, close: () => Promise<void>}>}
 */
export function serveFixtureSite(root) {
	const base = resolve(root);

	const server = createServer((request, response) => {
		const url = new URL(request.url ?? "/", "http://127.0.0.1");
		let pathname = decodeURIComponent(url.pathname);
		if (pathname === "/" || pathname === "") pathname = "/index.html";

		// Path traversal. `normalize` then a prefix check, because
		// `normalize` alone does not stop `/../../secret` - it produces a path
		// that is perfectly valid and outside the root.
		const target = normalize(join(base, pathname));
		if (target !== base && !target.startsWith(base + sep)) {
			response.writeHead(403).end("forbidden");
			return;
		}

		let stats;
		try {
			stats = statSync(target);
		} catch {
			response.writeHead(404).end("not found");
			return;
		}
		if (!stats.isFile()) {
			response.writeHead(404).end("not found");
			return;
		}

		response.writeHead(200, {
			"content-type": TYPES[extname(target)] ?? "application/octet-stream",
			// The React-style re-render fixture replaces a node every 2s. A cache
			// would hide that between runs, which is the one behaviour the
			// staleness test depends on.
			"cache-control": "no-store",
		});
		createReadStream(target).pipe(response);
	});

	return new Promise((fulfil, reject) => {
		server.once("error", reject);
		server.listen(0, "127.0.0.1", () => {
			const address = server.address();
			const port = typeof address === "object" && address ? address.port : 0;
			fulfil({
				origin: `http://127.0.0.1:${port}`,
				close: () =>
					new Promise((done) => {
						server.closeAllConnections?.();
						server.close(() => done());
					}),
			});
		});
	});
}
