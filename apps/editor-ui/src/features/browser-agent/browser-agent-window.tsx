"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { isNativeShell } from "@/features/editor/bridge/native-event-bridge";
import { browserService } from "./browser-agent-client";
import type { BrowserCommandResult, BrowserObservation, BrowserStatus } from "./types";

interface ActivityEntry {
	at: string;
	message: string;
}

function applyObservation(
	result: BrowserCommandResult,
	setStatus: React.Dispatch<React.SetStateAction<BrowserStatus | null>>,
	setAddress: React.Dispatch<React.SetStateAction<string>>,
	log: (message: string) => void,
	note?: string,
) {
	const next = result.observation;
	if (next) {
		setStatus((current) => (current ? { ...current, observation: next } : current));
		setAddress(next.url);
		if (note) log(note);
		if (next.delta && (next.delta.added.length > 0 || next.delta.removed.length > 0)) {
			log(`Page changed: +${next.delta.added.length} −${next.delta.removed.length} elements`);
		}
	}
	const download = result.download as { id?: string; filename?: string; status?: string } | undefined;
	if (download?.id) log(`Download ${download.status ?? "requested"}: ${download.filename ?? download.id}`);
}

/**
 * Agent X Browser — floating Octavius-owned browser workspace.
 *
 * The real webpage renders in the Octavius-owned Chromium window (same session
 * Agent X drives over CDP). This shell is the Octavius chrome around it: tabs,
 * address bar, live structured page view, agent activity, takeover and
 * download state. It never renders screenshots or a fake DOM — the element
 * list below is the same live observation Agent X acts on.
 */
export function BrowserAgentWindow() {
	const [status, setStatus] = useState<BrowserStatus | null>(null);
	const [tabs, setTabs] = useState<string[]>([]);
	const [address, setAddress] = useState("");
	const [typeText, setTypeText] = useState("");
	const [selectedElement, setSelectedElement] = useState("");
	const [error, setError] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);
	const [minimized, setMinimized] = useState(false);
	const [activity, setActivity] = useState<ActivityEntry[]>([]);
	const booted = useRef(false);

	const log = useCallback((message: string) => {
		const at = new Date().toLocaleTimeString();
		setActivity((current) => [{ at, message }, ...current].slice(0, 8));
	}, []);

	useEffect(() => {
		if (booted.current) return;
		booted.current = true;
		void browserService
			.status()
			.then((s) => {
				setStatus(s);
				if (s.observation) setAddress(s.observation.url);
			})
			.catch(() => undefined);
		const unlisten = browserService.listen((observation: BrowserObservation) => {
			setStatus((current) => (current ? { ...current, observation } : current));
			setAddress(observation.url);
		});
		return () => unlisten?.();
	}, []);

	const run = useCallback(async (message: string, operation: () => Promise<BrowserCommandResult | unknown>) => {
		setBusy(true);
		setError(null);
		try {
			const result = (await operation()) as BrowserCommandResult;
			if (result && typeof result === "object" && ("observation" in result || "download" in result)) {
				applyObservation(result, setStatus, setAddress, log, message);
			} else if (message) log(message);
			if (result && typeof result === "object" && "tabs" in result && Array.isArray((result as { tabs: unknown }).tabs)) {
				setTabs((result as { tabs: string[] }).tabs);
			}
		} catch (reason) {
			setError(reason instanceof Error ? reason.message : String(reason));
		} finally {
			setBusy(false);
		}
	}, [log]);

	const open = () =>
		run("Browser opened", async () => {
			const s = await browserService.open();
			setStatus(s);
			return { observation: s.observation ?? undefined };
		});

	const observation = status?.observation;

	// Stopped (or never successfully polled): offer the Open entry instead of
	// rendering nothing. Rendering null here used to strand the user with no
	// way to start the browser from the UI — and the only rendered Open
	// button below was unreachable dead code.
	if (!status?.running) {
		return (
			<section
				aria-label="Agent X browser workspace"
				className="fixed bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-2xl border border-white/15 bg-[#17161c]/97 px-4 py-3 shadow-2xl backdrop-blur-xl"
			>
				<div className="mb-1 text-xs font-semibold text-white">Agent X Browser</div>
				<div className="mb-2 text-[11px] text-white/50">
					{!isNativeShell() ? (
						<>
							Not running inside the Tauri shell — native browser, web search, and
							native import are unavailable from a plain browser tab. Open the
							Octavius Studio desktop app. (DevTools: !!window.__TAURI_INTERNALS__
							should be true.)
						</>
					) : status ? (
						"Browser stopped. Open it to let the agent drive the web."
					) : (
						"Browser status unknown — the status check failed. Opening retries it."
					)}
				</div>
				{error ? <div className="mb-2 max-w-64 text-[11px] text-red-200">{error}</div> : null}
				<button
					type="button"
					onClick={open}
					disabled={busy}
					className="w-full rounded-md bg-[#b9a3ff] px-3 py-1.5 text-xs font-semibold text-[#17121f] disabled:opacity-50"
				>
					{busy ? "Opening…" : "Open browser"}
				</button>
			</section>
		);
	}
	if (minimized) {
		return (
			<button
				type="button"
				onClick={() => setMinimized(false)}
				className="fixed bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-full border border-white/15 bg-[#1c1b22]/95 px-4 py-2 text-xs text-white/80 shadow-2xl backdrop-blur-xl hover:bg-[#26242f]"
				aria-label="Restore Agent X browser"
			>
				Agent X Browser — {observation?.title || "ready"} · restore
			</button>
		);
	}

	const isUser = observation?.owner === "user";
	const authRequired = observation?.authState === "required";

	return (
		<section
			aria-label="Agent X browser workspace"
			className="fixed inset-x-3 top-14 bottom-24 z-50 flex flex-col overflow-hidden rounded-2xl border border-white/15 bg-[#17161c]/97 shadow-2xl backdrop-blur-xl transition-all duration-200 md:left-16 xl:right-[390px]"
		>
			<header className="flex items-center gap-2 border-b border-white/10 bg-[#211f29] px-3 py-2">
				<span className="text-sm">🌐</span>
				<div className="min-w-0">
					<div className="truncate text-xs font-semibold text-white">Agent X Browser</div>
					<div className="text-[10px] text-white/50">
						{isUser ? "User control" : "Agent control"} · {observation?.lifecycle ?? "ready"}
						{observation?.loading ? " · loading…" : ""} · Octavius-owned Chromium
					</div>
				</div>
				<div className="ml-auto flex items-center gap-1">
					<button type="button" className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10 hover:text-white" onClick={() => void browserService.bringToFront()} aria-label="Focus browser window">⤢</button>
					<button type="button" className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10 hover:text-white" onClick={() => void run("Browser minimized", () => browserService.minimize())} aria-label="Minimize browser">−</button>
					<button type="button" className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10 hover:text-white" onClick={() => void run("Browser maximized", () => browserService.maximize())} aria-label="Maximize browser">□</button>
					<button type="button" className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10 hover:text-white" onClick={() => setMinimized(true)} aria-label="Collapse workspace">▾</button>
					<button
						type="button"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10 hover:text-white"
						onClick={() => void run("Browser closed", async () => { await browserService.close(); await browserService.clearSession(); setStatus(null); return {}; })}
					>
						Close
					</button>
				</div>
			</header>

			<div className="flex items-center gap-1 overflow-x-auto border-b border-white/10 bg-[#1b1a21] px-2 py-1.5" role="tablist" aria-label="Browser tabs">
				{(tabs.length > 0 ? tabs : observation ? [observation.activeTabId] : []).map((tab) => (
					<button
						key={tab}
						role="tab"
						aria-selected={observation?.activeTabId === tab}
						type="button"
						onClick={() => void run(`Switched to ${tab}`, () => browserService.switchTab(tab))}
						disabled={busy}
						className={`max-w-44 truncate rounded-md px-2 py-1 text-[11px] ${observation?.activeTabId === tab ? "bg-white/15 text-white" : "text-white/55 hover:bg-white/10"}`}
					>
						{tab}
					</button>
				))}
				<button
					type="button"
					onClick={() => void run("New tab", () => browserService.createTab("https://example.com"))}
					disabled={busy}
					className="rounded-md px-2 py-1 text-[11px] text-white/55 hover:bg-white/10"
					aria-label="New tab"
				>
					+
				</button>
			</div>

			<div className="flex items-center gap-1 border-b border-white/10 p-2">
				<button type="button" className="rounded bg-white/5 px-2 py-1 text-xs text-white/80 hover:bg-white/10" onClick={() => void run("Back", () => browserService.back())} disabled={busy} aria-label="Back">←</button>
				<button type="button" className="rounded bg-white/5 px-2 py-1 text-xs text-white/80 hover:bg-white/10" onClick={() => void run("Forward", () => browserService.forward())} disabled={busy} aria-label="Forward">→</button>
				<button type="button" className="rounded bg-white/5 px-2 py-1 text-xs text-white/80 hover:bg-white/10" onClick={() => void run("Reloaded", () => browserService.reload())} disabled={busy} aria-label="Reload">↻</button>
				<input
					value={address}
					onChange={(e) => setAddress(e.target.value)}
					onKeyDown={(e) => { if (e.key === "Enter") void run(`Navigated`, () => browserService.navigate(address)); }}
					className="min-w-0 flex-1 rounded-md bg-black/30 px-2 py-1.5 font-mono text-[11px] text-white/85 outline-none ring-1 ring-white/10 focus:ring-[#b9a3ff]"
					aria-label="Browser address"
					spellCheck={false}
				/>
				<button
					type="button"
					className="rounded-md bg-[#b9a3ff] px-3 py-1.5 text-xs font-semibold text-[#17121f] disabled:opacity-50"
					onClick={() => void run("Navigated", () => browserService.navigate(address))}
					disabled={busy}
				>
					Go
				</button>
			</div>

			{authRequired ? (
				<div className="border-b border-amber-300/20 bg-amber-300/10 px-3 py-2 text-[11px] text-amber-200">
					This site needs sign-in. {isUser ? "Complete login/MFA/CAPTCHA in the browser, then Resume Agent." : "Take control to sign in — credentials never go to the model."}
				</div>
			) : null}

			<div className="flex items-center gap-2 border-b border-white/10 px-3 py-1.5 text-[11px]">
				<span className="truncate text-white/60">{observation?.title || "New tab"} · <span className="font-mono text-white/40">{observation?.url}</span></span>
				{isUser ? (
					<button type="button" className="ml-auto rounded border border-[#b9a3ff]/40 px-2 py-1 text-[#cabdff] hover:bg-[#b9a3ff]/10" onClick={() => void run("Agent resumed with fresh observation", () => browserService.resume())} disabled={busy}>
						Resume Agent
					</button>
				) : (
					<button type="button" className="ml-auto rounded border border-white/10 px-2 py-1 text-white/70 hover:bg-white/10" onClick={() => void run("User took control — agent input paused", () => browserService.takeControl())} disabled={busy}>
						Take Control
					</button>
				)}
				<button type="button" className="rounded border border-white/10 px-2 py-1 text-white/70 hover:bg-white/10" onClick={() => void run("Paused", () => browserService.pause())} disabled={busy}>Pause</button>
				<button type="button" className="rounded border border-white/10 px-2 py-1 text-white/70 hover:bg-white/10" onClick={() => void run(undefined as unknown as string, () => browserService.observe())} disabled={busy}>Observe</button>
			</div>

			<div className="flex min-h-0 flex-1">
				<div className="flex min-w-0 flex-1 flex-col bg-[#f6f6f7] text-[#1c1c22]">
					<div className="border-b border-black/10 px-3 py-1.5 text-[10px] uppercase tracking-wide text-black/45">
					 Live page · same session the agent drives · untrusted web content
					</div>
					<div className="min-h-0 flex-1 overflow-auto px-3 py-2">
						{observation ? (
							<div className="space-y-2">
								<div className="text-sm font-semibold">{observation.title || "(untitled page)"}</div>
								{observation.relevantText ? (
									<p className="whitespace-pre-wrap text-xs leading-5 text-black/70">{observation.relevantText.slice(0, 1200)}</p>
								) : (
									<p className="text-xs text-black/40">Loading page content…</p>
								)}
								<div className="space-y-1">
									{observation.elements.slice(0, 40).map((el) => (
										<div key={el.id} className={`flex items-center gap-2 rounded-lg border px-2 py-1.5 text-xs ${selectedElement === el.id ? "border-[#7c63f5] bg-[#efeaff]" : "border-black/10 bg-white"}`}>
											<button
												type="button"
												onClick={() => setSelectedElement(el.id)}
												className="rounded bg-black/5 px-1.5 py-0.5 font-mono text-[10px] hover:bg-black/10"
											>
												{el.id}
											</button>
											<span className="shrink-0 rounded bg-black/5 px-1 py-0.5 font-mono text-[10px] text-black/55">{el.role}</span>
											<span className="min-w-0 flex-1 truncate">{el.credential ? "Credential field — value hidden" : el.name || "(no label)"}</span>
											{!el.enabled ? <span className="text-[10px] text-black/40">disabled</span> : null}
											<button
												type="button"
												disabled={busy || isUser || el.credential}
												title={el.credential ? "Credential fields need explicit authorization" : `Click ${el.id}`}
												onClick={() => void run(`Clicked ${el.id}`, () => browserService.click(el.id, undefined, observation ? { pageStateId: observation.pageStateId } : undefined))}
												className="rounded bg-black px-2 py-0.5 text-[11px] text-white disabled:opacity-30"
											>
												Click
											</button>
										</div>
									))}
									{observation.elements.length === 0 ? <div className="text-xs text-black/40">No interactive elements observed yet.</div> : null}
								</div>
							</div>
						) : (
							<div className="text-xs text-black/40">No observation yet.</div>
						)}
					</div>
					<div className="flex items-center gap-1 border-t border-black/10 p-2">
						<span className="font-mono text-[10px] text-black/45">{selectedElement || "select an element"}</span>
						<input
							value={typeText}
							onChange={(e) => setTypeText(e.target.value)}
							placeholder={selectedElement ? `Type into ${selectedElement}…` : "Select an element first"}
							className="min-w-0 flex-1 rounded-md border border-black/15 bg-white px-2 py-1.5 text-xs outline-none focus:border-[#7c63f5]"
							aria-label="Type into selected element"
						/>
						<button
							type="button"
							disabled={busy || isUser || !selectedElement}
							onClick={() => void run(`Typed into ${selectedElement}`, () => browserService.type(selectedElement, typeText, undefined, observation ? { pageStateId: observation.pageStateId } : undefined))}
							className="rounded-md bg-black px-3 py-1.5 text-xs text-white disabled:opacity-30"
						>
							Type
						</button>
					</div>
				</div>

				<aside className="hidden w-60 shrink-0 flex-col border-l border-white/10 bg-[#1b1a21] md:flex">
					<div className="border-b border-white/10 px-3 py-2 text-[10px] uppercase tracking-wide text-white/40">Agent activity</div>
					<div className="min-h-0 flex-1 overflow-auto px-3 py-2">
						{activity.length === 0 ? <div className="text-[11px] text-white/35">Actions will appear here as the agent works.</div> : null}
						{activity.map((entry, i) => (
							<div key={`${entry.at}-${i}`} className="mb-1.5 text-[11px] leading-4">
								<span className="font-mono text-[10px] text-white/30">{entry.at} </span>
								<span className="text-white/70">{entry.message}</span>
							</div>
						))}
					</div>
					<div className="border-t border-white/10 px-3 py-2 text-[10px] text-white/35">
						One browser · shared session · {observation?.pageStateId ?? "no page"} · {observation?.changedSincePreviousState ? "changed" : "unchanged"}
					</div>
				</aside>
			</div>

		{error ? <div className="border-t border-red-400/20 bg-red-500/10 px-3 py-1.5 text-[11px] text-red-200">{error}</div> : null}
		</section>
	);
}
