"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
	clearActivity,
	phraseFor,
	pushActivity,
	useActivity,
} from "./activity-feed";
import { browserService } from "./browser-agent-client";
import { useEmbeddedBrowserSurface } from "./embedded-surface";
import {
	ACTION_GROUPS,
	type ActionGroup,
	filterGroups,
	groupElements,
} from "./grouping";
import { ownershipView } from "./ownership";
import { summarizeModel } from "./perception-projection";
import type {
	BrowserCommandResult,
	BrowserObservation,
	BrowserStatus,
	PageElement,
	PageEntity,
	PageModel,
	PerceptionIntent,
} from "./types";

/** How many elements the panel shows before it says so. */
const MAX_SHOWN = 60;

/**
 * Agent X Browser — floating Octavius-owned browser workspace.
 *
 * The real webpage renders in the embedded child WebView2 (the same session
 * Agent X drives over CDP), positioned over the surface below by the native
 * host. This shell is the Octavius chrome around it: tabs, address, takeover
 * controls, and the structured model Agent X acts on.
 *
 * **It never renders screenshots or a fake DOM.** The panel below is the same
 * structured model Agent X acts on — the same refs, the same entity grouping, the
 * same diff. Showing a picture of the page would be a *different* thing from
 * showing what the agent sees, and a user comparing the two would be comparing
 * two different sources of truth.
 */
export function BrowserAgentWindow() {
	const [status, setStatus] = useState<BrowserStatus | null>(null);
	const [model, setModel] = useState<PageModel | null>(null);
	const [tabs, setTabs] = useState<
		{ id: string; title: string; url: string }[]
	>([]);
	const [address, setAddress] = useState("");
	const [typeText, setTypeText] = useState("");
	const [selectedRef, setSelectedRef] = useState("");
	// The panel's own refresh intent. Fixed: the user expresses intent through
	// Agent X; the panel never picks the capability. Agent X's own perceive
	// calls carry their own intent through the tool — this state only feeds
	// the manual refresh below.
	const [intent] = useState<PerceptionIntent>("generic");
	const [error, setError] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);
	const [minimized, setMinimized] = useState(false);
	const [hidden, setHidden] = useState(false);
	/** `null` until the first action reports one. */
	const [cursor, setCursor] = useState<"os" | "cdp-fallback" | null>(null);
	const activity = useActivity();
	const booted = useRef(false);
	/**
	 * The rectangle native paints the embedded browser into. React only ever
	 * reports this element's geometry (see `embedded-surface.ts`); the child
	 * `WS_CHILD` window, its session, and its lifetime are all native-owned.
	 * Reporting is active exactly while this panel is on screen: unmounting
	 * hides the browser but never destroys it.
	 */
	const surfaceRef = useRef<HTMLDivElement | null>(null);
	const { session: embeddedSession, error: embeddedError } =
		useEmbeddedBrowserSurface(surfaceRef, !hidden && !minimized);

	const perceive = useCallback(
		async (nextIntent: PerceptionIntent = intent) => {
			const next = await browserService.perceive({
				level: 2,
				intent: nextIntent,
			});
			setModel(next);
			setAddress(next.page.url);
			return next;
		},
		[intent],
	);

	useEffect(() => {
		if (booted.current) return;
		booted.current = true;
		void browserService
			.status()
			.then(async (s) => {
				setStatus(s);
				if (s.observation) setAddress(s.observation.url);
				if (s.running) {
					// Best-effort. A failed first perceive leaves the panel showing
					// the legacy observation rather than nothing.
					await perceive().catch(() => undefined);
				}
			})
			.catch(() => undefined);
		const unlisten = browserService.listen(
			(observation: BrowserObservation) => {
				setStatus((current) =>
					current ? { ...current, observation } : current,
				);
				setAddress(observation.url);
			},
		);
		return () => unlisten?.();
		// `perceive` is stable for the life of the intent; re-running this on every
		// intent change would re-perceive in a loop.
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, []);

	const run = useCallback(
		async (
			message: string,
			operation: () => Promise<BrowserCommandResult | unknown>,
		) => {
			setBusy(true);
			setError(null);
			if (message) pushActivity("user", message);
			try {
				const result = (await operation()) as BrowserCommandResult;
				if (result && typeof result === "object") {
					if ("observation" in result && result.observation) {
						setStatus((current) =>
							current
								? {
										...current,
										observation: result.observation as BrowserObservation,
									}
								: current,
						);
					}
					if (result.model) setModel(result.model);
					// The cursor verdict is a §5.7 diagnostic. Surfaced only when it
					// is NOT the happy path, so a persistent badge means a guard is
					// genuinely failing rather than being decoration.
					const verdict = (result as { result?: { cursor?: string } }).result
						?.cursor;
					if (verdict === "os" || verdict === "cdp-fallback")
						setCursor(verdict);
					const download = result.download;
					if (download?.id) {
						pushActivity(
							"system",
							`Download ${download.status ?? "requested"}: ${download.filename ?? download.id}`,
						);
					}
				}
				const nextTabs = (
					result as { tabs?: { id: string; title: string; url: string }[] }
				)?.tabs;
				if (Array.isArray(nextTabs)) setTabs(nextTabs);
			} catch (reason) {
				const message =
					reason instanceof Error ? reason.message : String(reason);
				setError(message);
				// The code is kept separate from the prose so the feed shows what
				// happened, and `setError` shows what to do about it.
				const code = message.split(":")[0]?.trim() ?? "";
				pushActivity(
					"system",
					code ? `${code} — action refused` : "Action refused",
				);
			} finally {
				setBusy(false);
			}
		},
		[],
	);

	const observation = status?.observation;
	const ownership = ownershipView(model, observation?.owner);
	const activeTabId = model?.tab.id ?? observation?.activeTabId ?? "";

	// What the panel filters by is DERIVED from agent-owned state, never picked
	// by the user: an auth wall narrows to the auth groups, everything else
	// shows the generic slice. The locked rule is "the user expresses intent;
	// Agent X chooses the internal capability" — a "What the agent is doing"
	// picker inverts it, so there is no picker. The read-only status line
	// below reports; it never decides.
	const viewIntent: PerceptionIntent =
		ownership.state === "auth_required" ||
		ownership.state === "captcha_required"
			? "auth"
			: "generic";

	// Group, filter by the derived intent, then cap — the same three steps the
	// worker runs, in the same order. `grouping.ts` explains why this is a
	// mirrored copy and which test proves the two agree.
	const grouped = useMemo(() => {
		if (!model) return null;
		return filterGroups(groupElements(model.interactive, 40), viewIntent);
	}, [model, viewIntent]);

	// A hide that preserved the session would be a lie if it called `close()`.
	// §78: hide ≠ cancel. The session, its tabs and its page state all survive.
	const hide = () => {
		// Pausing the *input* half only. The browser keeps running and stays
		// visible in its own window, so a mid-task hide cannot orphan a run.
		void browserService.pause().catch(() => undefined);
		pushActivity(
			"system",
			"Panel hidden — the browser session is still running",
		);
		setHidden(true);
	};

	useEffect(() => {
		if (!hidden) return;
		const onKey = (event: KeyboardEvent) => {
			if (event.key === "Escape") setHidden(false);
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	}, [hidden]);

	if (hidden) {
		return (
			<button
				type="button"
				onClick={() => setHidden(false)}
				className="fixed bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-full border border-white/15 bg-[#1c1b22]/95 px-4 py-2 text-xs text-white/80 shadow-2xl"
				aria-label="Show Agent X browser panel"
			>
				Agent X Browser — session still running · show panel
			</button>
		);
	}

	// The browser is started manually, outside this panel. When it is not
	// running there is deliberately NOTHING to render: the old stopped-state
	// card, with its manual Open button and its "open it to let the agent
	// drive the web" prompt, was an affordance the product does not want — the
	// user opens the browser themselves and the agent drives it from then on. A
	// prompt that can only ever offer the one action the user has already
	// decided against is noise, and it was also the surface that surfaced a bare
	// `fetch failed` with no other context.
	if (!status?.running) {
		return null;
	}

	if (minimized) {
		return (
			<button
				type="button"
				onClick={() => setMinimized(false)}
				className="fixed bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-full border border-white/15 bg-[#1c1b22]/95 px-4 py-2 text-xs text-white/80 shadow-2xl"
				aria-label="Restore Agent X browser"
			>
				Agent X Browser — {model?.page.title || observation?.title || "ready"} ·
				restore
			</button>
		);
	}

	return (
		<section
			aria-label="Agent X browser workspace"
			className="fixed inset-x-3 top-14 bottom-24 z-50 flex flex-col overflow-hidden rounded-2xl border border-white/15 bg-[#17161c]/97 shadow-2xl md:left-16 xl:right-[390px]"
		>
			<header className="flex items-center gap-2 border-b border-white/10 bg-[#211f29] px-3 py-2">
				<span className="text-sm">🌐</span>
				<div className="min-w-0">
					<div className="truncate text-xs font-semibold text-white">
						Agent X Browser
					</div>
					{/* Ownership is rendered from the machine, never from a button
					    state. See ownership.ts for what that prevents. */}
					<div className="flex items-center gap-1.5 text-[10px] text-white/50">
						<span
							data-testid="ownership-state"
							data-state={ownership.state}
							className="rounded bg-white/10 px-1.5 py-0.5 text-white/70"
						>
							{ownership.label}
						</span>
						{model?.page.loading ? <span>loading…</span> : null}
						<span>Octavius-owned Chromium</span>
						{cursor === "cdp-fallback" ? (
							<span
								data-testid="cursor-badge"
								className="rounded bg-amber-300/20 px-1.5 py-0.5 text-amber-200"
								title="A cursor guard is failing, so the agent is clicking without moving the real pointer."
							>
								pointer hidden
							</span>
						) : cursor === "os" ? (
							<span className="rounded bg-emerald-300/15 px-1.5 py-0.5 text-emerald-200">
								pointer visible
							</span>
						) : null}
					</div>
				</div>
				<div className="ml-auto flex items-center gap-1">
					<button
						type="button"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10"
						onClick={() =>
							void run("Focusing the browser window", () =>
								browserService.bringToFront(),
							)
						}
						aria-label="Focus browser window"
					>
						⤢
					</button>
					<button
						type="button"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10"
						onClick={() =>
							void run("Minimizing", () => browserService.minimize())
						}
						aria-label="Minimize browser window"
					>
						−
					</button>
					<button
						type="button"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10"
						onClick={() => setMinimized(true)}
						aria-label="Collapse the workspace panel"
					>
						▾
					</button>
					{/* Hide, not Close. `close()` tears Chromium down and loses the
					    session, its tabs and its page state; §78 requires hide ≠ cancel. */}
					<button
						type="button"
						data-testid="hide-panel"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10"
						onClick={hide}
					>
						Hide
					</button>
				</div>
			</header>

			<div
				className="flex items-center gap-1 overflow-x-auto border-b border-white/10 bg-[#1b1a21] px-2 py-1.5"
				role="tablist"
				aria-label="Browser tabs"
			>
				{(tabs.length > 0
					? tabs
					: activeTabId
						? [
								{
									id: activeTabId,
									title: observation?.title ?? activeTabId,
									url: observation?.url ?? "",
								},
							]
						: []
				).map((tab) => (
					<button
						key={tab.id}
						role="tab"
						aria-selected={activeTabId === tab.id}
						type="button"
						onClick={() =>
							void run(`Switched to ${tab.title || tab.id}`, async () => {
								const result = await browserService.switchTab(tab.id);
								// Switching tabs changes the page, and therefore the ref
								// epoch. Re-perceiving is not optional here.
								await perceive().catch(() => undefined);
								return result;
							})
						}
						disabled={busy}
						title={tab.url}
						className={`max-w-44 truncate rounded-md px-2 py-1 text-[11px] ${
							activeTabId === tab.id
								? "bg-white/15 text-white"
								: "text-white/55 hover:bg-white/10"
						}`}
					>
						{tab.title || tab.id}
					</button>
				))}
				<button
					type="button"
					onClick={() =>
						void run("Opening a tab", () => browserService.createTab())
					}
					disabled={busy}
					className="rounded-md px-2 py-1 text-[11px] text-white/55 hover:bg-white/10"
					aria-label="New tab"
				>
					+
				</button>
			</div>

			<div className="flex items-center gap-1 border-b border-white/10 p-2">
				<button
					type="button"
					className="rounded bg-white/5 px-2 py-1 text-xs text-white/80"
					onClick={() => void run("Going back", () => browserService.back())}
					disabled={busy}
					aria-label="Back"
				>
					←
				</button>
				<button
					type="button"
					className="rounded bg-white/5 px-2 py-1 text-xs text-white/80"
					onClick={() =>
						void run("Going forward", () => browserService.forward())
					}
					disabled={busy}
					aria-label="Forward"
				>
					→
				</button>
				<button
					type="button"
					className="rounded bg-white/5 px-2 py-1 text-xs text-white/80"
					onClick={() => void run("Reloading", () => browserService.reload())}
					disabled={busy}
					aria-label="Reload"
				>
					↻
				</button>
				<input
					value={address}
					onChange={(e) => setAddress(e.target.value)}
					onKeyDown={(e) => {
						if (e.key === "Enter") {
							void run("Navigating", async () => {
								const result = await browserService.navigate(address);
								await perceive().catch(() => undefined);
								return result;
							});
						}
					}}
					className="min-w-0 flex-1 rounded-md bg-black/30 px-2 py-1.5 font-mono text-[11px] text-white/85 outline-none ring-1 ring-white/10"
					aria-label="Browser address"
					spellCheck={false}
				/>
			</div>

			{/* The auth banner distinguishes the two walls. A CAPTCHA behind a
			    "sign in" message sends the user looking for a form that is not there. */}
			{ownership.state === "auth_required" ||
			ownership.state === "captcha_required" ? (
				<div
					data-testid="auth-banner"
					className="border-b border-amber-300/20 bg-amber-300/10 px-3 py-2 text-[11px] text-amber-200"
				>
					{ownership.hint}
				</div>
			) : null}

			<div className="flex items-center gap-2 border-b border-white/10 px-3 py-1.5 text-[11px]">
				<span className="truncate text-white/60">
					{model?.page.title || observation?.title || "New tab"}
				</span>
				{model ? (
					<span
						aria-label="What the agent is doing"
						className="rounded bg-white/5 px-1.5 py-0.5 text-[10px] text-white/60"
					>
						{ownership.label}
					</span>
				) : null}
				{ownership.action === "resume" ? (
					<button
						type="button"
						className="ml-auto rounded border border-[#b9a3ff]/40 px-2 py-1 text-[#cabdff]"
						onClick={() =>
							void run("Handing control back to the agent", async () => {
								const result = await browserService.resume();
								await perceive().catch(() => undefined);
								return result;
							})
						}
						disabled={busy}
					>
						Resume Agent
					</button>
				) : (
					<button
						type="button"
						className="ml-auto rounded border border-white/10 px-2 py-1 text-white/70"
						onClick={() =>
							void run("Taking control — agent input paused", () =>
								browserService.takeControl(),
							)
						}
						disabled={busy}
					>
						Take Control
					</button>
				)}
			</div>

			{/*
			 * The embedded browser surface. Native paints the child WebView2 into
			 * exactly this rectangle; React only reports its geometry (see
			 * `embedded-surface.ts`). When the host is live the placeholder below is
			 * covered by the real page — it is what a screenshot-less web preview,
			 * a test renderer, or a shell without the host sees instead.
			 */}
			<div
				ref={surfaceRef}
				data-testid="embedded-browser-surface"
				aria-label="Live browser page"
				className="h-[38%] min-h-52 shrink-0 border-b border-white/10 bg-black/45"
			>
				{embeddedSession?.live ? null : (
					<div className="flex h-full flex-col items-center justify-center gap-1 px-4 text-center">
						<div className="text-[11px] text-white/55">
							Live page renders here — inside Octavius, no separate window
						</div>
						<div className="max-w-full truncate font-mono text-[10px] text-white/35">
							{embeddedError ??
								(embeddedSession
									? "Starting the embedded browser…"
									: "Waiting for the browser surface…")}
						</div>
					</div>
				)}
			</div>

			<div className="flex min-h-0 flex-1">
				<div className="flex min-w-0 flex-1 flex-col bg-[#f6f6f7] text-[#1c1c22]">
					<div className="border-b border-black/10 px-3 py-1.5 text-[10px] uppercase tracking-wide text-black/45">
						Live page · same session the agent drives · untrusted web content
					</div>
					<div className="min-h-0 flex-1 overflow-auto px-3 py-2">
						{model ? (
							<div className="space-y-3">
								<div className="text-sm font-semibold">
									{model.page.title || "(untitled page)"}
								</div>
								<div className="text-[11px] text-black/50">
									{summarizeModel(model)}
								</div>
								<DiffStrip model={model} />
								<EntityList
									entities={model.entities}
									elements={model.interactive}
								/>
								<GroupedElements
									groups={
										grouped?.groups ??
										({} as Record<ActionGroup, PageElement[]>)
									}
									dropped={grouped?.dropped ?? {}}
									truncated={grouped?.truncated === true}
									selectedRef={selectedRef}
									onSelect={setSelectedRef}
									canAct={ownership.mayAct}
									busy={busy}
									pageStateId={model.page.stateId}
									onAct={(element) =>
										void run(`Clicking ${element.name || element.ref}`, () =>
											browserService.clickRef(element.ref, model.page.stateId),
										)
									}
								/>
							</div>
						) : (
							<div className="text-xs text-black/40">
								No page model yet. Press Read to ask the agent what it can see.
							</div>
						)}
					</div>
					<div className="flex items-center gap-1 border-t border-black/10 p-2">
						<span className="font-mono text-[10px] text-black/45">
							{selectedRef || "select an element"}
						</span>
						<input
							value={typeText}
							onChange={(e) => setTypeText(e.target.value)}
							placeholder={
								selectedRef
									? `Type into ${selectedRef}…`
									: "Select an element first"
							}
							className="min-w-0 flex-1 rounded-md border border-black/15 bg-white px-2 py-1.5 text-xs outline-none"
							aria-label="Type into selected element"
						/>
						<button
							type="button"
							disabled={busy || !ownership.mayAct || !selectedRef || !model}
							onClick={() =>
								void run("Typing into the selected field", async () => {
									if (!model) return {};
									return browserService.act("type", {
										ref: selectedRef,
										text: typeText,
										pageStateId: model.page.stateId,
									});
								})
							}
							className="rounded-md bg-black px-3 py-1.5 text-xs text-white disabled:opacity-30"
						>
							Type
						</button>
					</div>
				</div>

				<aside className="hidden w-64 shrink-0 flex-col border-l border-white/10 bg-[#1b1a21] md:flex">
					<div className="border-b border-white/10 px-3 py-2 text-[10px] uppercase tracking-wide text-white/40">
						Agent activity
					</div>
					<div className="min-h-0 flex-1 overflow-auto px-3 py-2">
						{activity.length === 0 ? (
							<div className="text-[11px] text-white/35">
								Phases appear here as the agent works.
							</div>
						) : null}
						{activity.map((entry) => (
							<div key={entry.id} className="mb-1.5 text-[11px] leading-4">
								<span className="font-mono text-[10px] text-white/30">
									{new Date(entry.at).toLocaleTimeString()}{" "}
								</span>
								<span
									className={
										entry.source === "user" ? "text-white/55" : "text-white/75"
									}
								>
									{entry.message}
								</span>
							</div>
						))}
					</div>
					<div className="border-t border-white/10 px-3 py-2 text-[10px] text-white/35">
						One browser · shared session
					</div>
				</aside>
			</div>

			{error ? (
				<div className="border-t border-red-400/20 bg-red-500/10 px-3 py-1.5 text-[11px] text-red-200">
					{error}
				</div>
			) : null}
		</section>
	);
}

/**
 * The diff strip.
 *
 * Omitted entirely when there is nothing to say. A line that always reads
 * "unchanged" is a line the eye skips — and then it also skips the turn it
 * changes.
 */
function DiffStrip({ model }: { model: PageModel }) {
	const diff = model.diff;
	if (!diff) return null;
	if (diff.navigation) {
		return (
			<div
				data-testid="diff-strip"
				className="rounded bg-black/5 px-2 py-1 text-[11px] text-black/60"
			>
				The page navigated.
			</div>
		);
	}
	const parts: string[] = [];
	if (diff.added.length) parts.push(`+${diff.added.length} new`);
	if (diff.removed.length) parts.push(`−${diff.removed.length} gone`);
	if (diff.entitiesAdded.length)
		parts.push(`+${diff.entitiesAdded.length} results`);
	// Resolved against the CURRENT model, not the previous one: a changed ref may
	// have been renamed, and printing the old name would describe a control that
	// no longer exists.
	const byRef = new Map(model.interactive.map((e) => [e.ref, e]));
	for (const change of diff.changed.slice(0, 3)) {
		const element = byRef.get(change.ref);
		parts.push(`${element?.name ?? change.ref} ${change.fields.join("/")}`);
	}
	if (!parts.length) return null;
	return (
		<div
			data-testid="diff-strip"
			className="rounded bg-black/5 px-2 py-1 text-[11px] text-black/60"
		>
			Changed: {parts.join(" · ")}
		</div>
	);
}

/**
 * The detected results, each showing the refs it owns.
 *
 * This is the piece that makes "the third result's Download button" legible to a
 * person. Without it, forty Download buttons in a flat list are forty identical
 * rows and the human cannot tell which one the agent is about to press.
 */
function EntityList({
	entities,
	elements,
}: {
	entities: PageEntity[];
	elements: PageElement[];
}) {
	if (!entities.length) return null;
	const byOrdinal = new Map(elements.map((e) => [e.ordinal, e]));
	return (
		<div className="space-y-1" data-testid="entity-list">
			{entities.slice(0, 12).map((entity) => (
				<div
					key={entity.id}
					className="rounded border border-black/10 bg-white px-2 py-1.5"
				>
					<div className="flex items-center gap-2 text-[11px]">
						<span className="rounded bg-black/5 px-1 font-mono text-[10px] text-black/50">
							#{entity.ordinal}
						</span>
						<span className="min-w-0 flex-1 truncate font-medium">
							{entity.label ?? "(unlabelled result)"}
						</span>
					</div>
					{Object.entries(entity.refs).length ? (
						<div className="mt-1 flex flex-wrap gap-1">
							{Object.entries(entity.refs).map(([kind, ref]) => (
								<span
									key={`${entity.id}-${kind}`}
									className="rounded bg-black/5 px-1 font-mono text-[10px] text-black/50"
									title={`${kind} control of result ${entity.ordinal}`}
								>
									{kind}: {ref}
								</span>
							))}
						</div>
					) : null}
					{/* The child elements, so a human can see which control on the
					    card each ref actually is. */}
					<div className="mt-1 flex flex-wrap gap-1 text-[10px] text-black/40">
						{elements
							.filter(
								(e) => e.ordinal === entity.ordinal && e.role !== "listitem",
							)
							.map((e) => (
								<span key={e.ref}>
									{e.ref} {e.role}
									{byOrdinal.get(e.ordinal) ? "" : ""}
								</span>
							))}
					</div>
				</div>
			))}
			{entities.length > 12 ? (
				<div className="text-[10px] text-black/40">
					+{entities.length - 12} more results
				</div>
			) : null}
		</div>
	);
}

/** The action groups, in the order a person is most likely working through them. */
const GROUP_ORDER = ACTION_GROUPS;

function GroupedElements({
	groups,
	truncated,
	dropped,
	selectedRef,
	onSelect,
	canAct,
	busy,
	onAct,
}: {
	groups: Record<ActionGroup, PageElement[]>;
	truncated: boolean;
	dropped: Record<string, number>;
	selectedRef: string;
	onSelect: (ref: string) => void;
	canAct: boolean;
	busy: boolean;
	pageStateId: string;
	onAct: (element: PageElement) => void;
}) {
	const shown = GROUP_ORDER.flatMap((name) =>
		(groups?.[name] ?? []).slice(0, MAX_SHOWN),
	);
	if (!shown.length) {
		return (
			<div className="text-xs text-black/40">
				No actionable elements on this page.
			</div>
		);
	}
	return (
		<div className="space-y-2">
			{GROUP_ORDER.map((name) => {
				const items = groups?.[name];
				if (!items?.length) return null;
				return (
					<div key={name} data-testid={`group-${name}`}>
						<div className="mb-1 text-[10px] uppercase tracking-wide text-black/40">
							{name} · {items.length}
							{dropped[name] ? ` · ${dropped[name]} not shown` : ""}
						</div>
						<div className="space-y-1">
							{items.slice(0, MAX_SHOWN).map((element) => (
								<div
									key={element.ref}
									data-testid={`element-${element.ref}`}
									className={`flex items-center gap-2 rounded-lg border px-2 py-1.5 text-xs ${
										selectedRef === element.ref
											? "border-[#7c63f5] bg-[#efeaff]"
											: "border-black/10 bg-white"
									}`}
								>
									<button
										type="button"
										onClick={() => onSelect(element.ref)}
										className="rounded bg-black/5 px-1.5 py-0.5 font-mono text-[10px]"
									>
										{element.ref}
									</button>
									<span className="shrink-0 rounded bg-black/5 px-1 py-0.5 font-mono text-[10px] text-black/55">
										{element.role}
									</span>
									<span className="min-w-0 flex-1 truncate">
										{element.credential !== "none"
											? `Credential field (${element.credential}) — value hidden`
											: element.name || "(no label)"}
									</span>
									{element.confidence === "low" ? (
										<span
											className="text-[10px] text-black/40"
											title="The adapter is not confident it read this element correctly."
										>
											low confidence
										</span>
									) : null}
									{!element.enabled ? (
										<span className="text-[10px] text-black/40">disabled</span>
									) : null}
									{element.actions.includes("click") ? (
										<button
											type="button"
											disabled={
												busy || !canAct || element.credential !== "none"
											}
											title={
												element.credential !== "none"
													? "Credential fields are never typed into by the agent"
													: "Click this control"
											}
											onClick={() => onAct(element)}
											className="rounded bg-black px-2 py-0.5 text-[11px] text-white disabled:opacity-30"
										>
											Click
										</button>
									) : null}
								</div>
							))}
						</div>
					</div>
				);
			})}
			{truncated ? (
				<div className="text-[10px] text-black/45">
					Some groups were capped. The agent sees the same caps, so neither of
					us is working from a different list.
				</div>
			) : null}
		</div>
	);
}

export { clearActivity, phraseFor, pushActivity };
