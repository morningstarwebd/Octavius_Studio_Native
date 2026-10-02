// Fixture behaviour, exposed on one global so each page can enable only the
// pieces it needs.
//
// ## Design rules
//
// **Deterministic above all.** Every wait is expressed in DOM mutation, never in
// a timeout, and nothing randomises. A perception test that flakes is a test
// people delete.
//
// **Test-visible state lives in the DOM.** `#log` accumulates a human-readable
// trace of what happened, so an assertion can ask the page what it did rather
// than the test guessing from timing.
//
// **No timers as synchronisation.** `setTimeout` drives the self-replacing node
// because "replaces itself every 2s" is the behaviour under test - but nothing
// *waits* on a timer. Everything else signals by mutating the DOM.

/** @type {Record<string, any>} */
const registry = {};

/** @param {string} text */
function log(text) {
	const target = document.getElementById("log");
	if (target) target.textContent += `${text}\n`;
}
registry.log = log;

/**
 * A node that replaces itself every `intervalMs`.
 *
 * This is the staleness fixture. A React-style re-render does not mutate the
 * existing DOM node - it throws it away and builds a new one, so the old node's
 * backend id is gone while the *thing the user sees* is unchanged. A ref that
 * survives only on node identity dies here; one that re-acquires by fingerprint
 * does not.
 *
 * The counter is what makes the replacement observable: if it does not advance,
 * the re-render did not happen and a passing staleness test means nothing.
 *
 * @param {{selector: string, intervalMs?: number, label?: string}} options
 */
registry.selfReplacing = ({ selector, intervalMs = 2000, label = "churn" }) => {
	const host = document.querySelector(selector);
	if (!host) throw new Error(`selfReplacing: no host at ${selector}`);
	let generation = 0;
	const render = () => {
		generation += 1;
		// Replace, never edit. `replaceWith` is the whole point: an in-place text
		// update would keep the same node and the test would prove nothing.
		const next = document.createElement("div");
		next.id = "churn";
		next.dataset.generation = String(generation);
		next.textContent = `${label} generation ${generation}`;
		host.replaceWith(next);
		log(`${label} replaced: generation ${generation}`);
	};
	render();
	const handle = setInterval(render, intervalMs);
	return {
		stop: () => clearInterval(handle),
		/** Force a replacement now, so a test need not wait 2s. */
		now: render,
		generation: () => generation,
	};
};

/**
 * Append a batch of cards when the sentinel scrolls into view.
 *
 * Used to assert that a diff is **added only**: after the scroll, the second
 * perceive must report the original twenty cards unchanged plus the new ones,
 * and must not report the originals as changed. A "storm" - every card reported
 * as new - is the specific failure this exists to catch, and it is what a
 * naive implementation produces when it has no stable identity for a node.
 *
 * @param {{sentinel: string, grid: string, marker: string, count: string, batchSize: number, total: number, label: string}} options
 */
registry.infiniteScroll = ({
	sentinel,
	grid,
	marker,
	count,
	batchSize,
	total,
	label,
}) => {
	const sentinelNode = document.querySelector(sentinel);
	const gridNode = document.querySelector(grid);
	const markerNode = document.querySelector(marker);
	const countNode = document.querySelector(count);
	if (!sentinelNode || !gridNode) throw new Error("infiniteScroll: missing nodes");

	let loaded = gridNode.children.length;
	const observer = new IntersectionObserver((entries) => {
		for (const entry of entries) {
			if (!entry.isIntersecting) continue;
			if (loaded >= total) continue;
			const fragment = document.createDocumentFragment();
			for (let i = 0; i < Math.min(batchSize, total - loaded); i += 1) {
				loaded += 1;
				const item = document.createElement("li");
				const article = document.createElement("article");
				const heading = document.createElement("h3");
				const link = document.createElement("a");
				const number = String(loaded).padStart(2, "0");
				link.href = `/item-${number}.html`;
				link.textContent = `${label} ${number} — loaded`;
				heading.append(link);
				const meta = document.createElement("p");
				meta.className = "meta";
				meta.textContent = `Site ${number} · loaded by scroll`;
				article.append(heading, meta);
				item.append(article);
				fragment.append(item);
			}
			gridNode.append(fragment);
			if (markerNode) markerNode.hidden = false;
			if (countNode) {
				countNode.dataset.total = String(loaded);
				countNode.textContent = `Showing ${loaded} results`;
			}
			log(`appended ${batchSize} cards; total ${loaded}`);
			if (loaded >= total) observer.disconnect();
		}
	});
	observer.observe(sentinelNode);
	return { loaded: () => loaded, observer };
};

/**
 * Drag-to-reorder, driven by real pointer events.
 *
 * Built on pointer events rather than HTML5 drag-and-drop deliberately: HTML5
 * DnD fires `dragstart`/`drop`, which CDP's `Input.dispatchMouseEvent` does not
 * produce, so a drag fixture built on it would pass in a real browser and fail
 * under the real input path - testing the wrong thing. Pointer events are what
 * the agent's `Input.dispatchMouseEvent` actually generates.
 *
 * @param {{list: string, handle?: string}} options
 */
registry.reorder = ({ list }) => {
	const listNode = document.querySelector(list);
	if (!listNode) throw new Error(`reorder: no list at ${list}`);

	const onPointerDown = (event) => {
		const item = /** @type {HTMLElement | null} */ (
			event.target instanceof Element ? event.target.closest("li") : null
		);
		if (!item) return;
		item.classList.add("dragging");
		/** @type {HTMLElement | null} */ (item).dataset.dragging = "true";
		log(`dragstart ${item.textContent?.trim()}`);

		const onMove = (moveEvent) => {
			const over = /** @type {HTMLElement | null} */ (
				moveEvent.target instanceof Element ? moveEvent.target.closest("li") : null
			);
			if (!over || over === item) return;
			// Insert *before* the element being hovered over, unless the dragged
			// item is already above it - otherwise the list flips back and forth
			// on every pointer move.
			const items = [...listNode.children];
			if (items.indexOf(item) < items.indexOf(over)) {
				over.after(item);
			} else {
				over.before(item);
			}
		};

		const onUp = () => {
			item.classList.remove("dragging");
			delete item.dataset.dragging;
			window.removeEventListener("pointermove", onMove);
			window.removeEventListener("pointerup", onUp);
			log(`drop ${item.textContent?.trim()}`);
			log(`order ${[...listNode.children].map((n) => n.textContent?.trim()).join(" | ")}`);
		};

		window.addEventListener("pointermove", onMove);
		window.addEventListener("pointerup", onUp);
	};

	listNode.addEventListener("pointerdown", onPointerDown);
	return { order: () => [...listNode.children].map((n) => n.textContent?.trim()) };
};

/**
 * A drop-upload zone.
 *
 * The zone records the filename rather than uploading anything: the assertion is
 * that the agent's file reached the right input, not that a server accepted it.
 */
registry.dropzone = ({ selector, input, output }) => {
	const zone = document.querySelector(selector);
	const fileInput = /** @type {HTMLInputElement | null} */ (document.querySelector(input));
	const out = document.querySelector(output);
	if (!zone || !fileInput || !out) throw new Error("dropzone: missing nodes");

	const show = (name) => {
		out.textContent = name ? `received ${name}` : "no file";
		log(name ? `drop received ${name}` : "drop received nothing");
	};

	// A `change` listener is what proves the *input* received the file, which is
	// the postcondition `browser_upload` promises. The drop handler alone would
	// not - a file can be dropped on the zone and never reach the input.
	fileInput.addEventListener("change", () => {
		show(fileInput.files?.[0]?.name ?? "");
	});

	zone.addEventListener("dragover", (event) => {
		event.preventDefault();
		zone.classList.add("over");
	});
	zone.addEventListener("dragleave", () => zone.classList.remove("over"));
	zone.addEventListener("drop", (event) => {
		event.preventDefault();
		zone.classList.remove("over");
		const file = event.dataTransfer?.files?.[0];
		if (!file) {
			show("");
			return;
		}
		const transfer = new DataTransfer();
		transfer.items.add(file);
		fileInput.files = transfer.files;
		fileInput.dispatchEvent(new Event("change", { bubbles: true }));
	});
	return { show };
};

/** Attach the registry to the page. One global, so each page opts in. */
window.__OCTAVIUS_FIXTURE__ = registry;
