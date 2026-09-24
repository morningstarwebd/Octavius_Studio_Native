"use client";

import { useEffect, useState } from "react";
import { browserService } from "./browser-agent-client";
import type { BrowserObservation, BrowserStatus } from "./types";

export function BrowserAgentMount() {
	const [status, setStatus] = useState<BrowserStatus | null>(null);
	const [address, setAddress] = useState("");
	const [error, setError] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);

	useEffect(() => {
		const unlisten = browserService.listen(
			(observation: BrowserObservation) => {
				setStatus((current) =>
					current ? { ...current, observation } : current,
				);
				setAddress(observation.url);
			},
		);
		void browserService.sessions().catch(() => undefined);
		return () => unlisten?.();
	}, []);

	const run = async (operation: () => Promise<unknown>) => {
		setBusy(true);
		setError(null);
		try {
			await operation();
		} catch (reason) {
			setError(reason instanceof Error ? reason.message : String(reason));
		} finally {
			setBusy(false);
		}
	};

	const open = () =>
		run(async () => {
			const next = await browserService.open();
			setStatus(next);
			if (next.observation) setAddress(next.observation.url);
		});
	const navigate = () =>
		run(async () => {
			const result = await browserService.navigate(address);
			const nextObservation = result.observation;
			if (nextObservation)
				setStatus((current) =>
					current ? { ...current, observation: nextObservation } : current,
				);
		});
	const observe = () =>
		run(async () => {
			const result = await browserService.observe();
			const nextObservation = result.observation;
			if (nextObservation)
				setStatus((current) =>
					current ? { ...current, observation: nextObservation } : current,
				);
		});

	if (!status?.running) {
		return (
			<button
				type="button"
				className="fixed bottom-5 right-5 z-50 rounded-md border border-white/15 bg-[#1d1b24] px-3 py-2 text-xs text-[#d8d0ff] shadow-xl"
				onClick={open}
				disabled={busy}
			>
				Open Agent X Browser
			</button>
		);
	}

	const observation = status.observation;
	return (
		<section
			className="fixed bottom-5 right-5 z-50 w-[min(560px,calc(100vw-32px))] overflow-hidden rounded-xl border border-white/15 bg-[#18171d]/95 text-[#ececf2] shadow-2xl backdrop-blur-xl"
			aria-label="Agent X browser controls"
		>
			<header className="flex items-center justify-between border-b border-white/10 bg-[#24212d] px-3 py-2">
				<div>
					<div className="text-xs font-semibold">Agent X Browser</div>
					<div className="text-[10px] text-white/50">
						{observation?.owner === "user" ? "User control" : "Agent control"} ·{" "}
						{observation?.lifecycle ?? "ready"}
					</div>
				</div>
				<div className="flex items-center gap-1">
					<button
						type="button"
						className="rounded px-1.5 py-1 text-xs text-white/60 hover:bg-white/10 hover:text-white"
						onClick={() => run(() => browserService.minimize())}
						aria-label="Minimize browser"
					>
						−
					</button>
					<button
						type="button"
						className="rounded px-1.5 py-1 text-xs text-white/60 hover:bg-white/10 hover:text-white"
						onClick={() => run(() => browserService.maximize())}
						aria-label="Maximize browser"
					>
						□
					</button>
					<button
						type="button"
						className="rounded px-2 py-1 text-xs text-white/60 hover:bg-white/10 hover:text-white"
						onClick={() =>
							run(async () => {
								await browserService.close();
								await browserService.clearSession();
							})
						}
					>
						Close
					</button>
				</div>
			</header>
			<div className="flex gap-1 border-b border-white/10 p-2">
				<button
					type="button"
					className="rounded bg-white/5 px-2 py-1 text-xs hover:bg-white/10"
					onClick={() => run(() => browserService.back())}
					disabled={busy}
				>
					←
				</button>
				<button
					type="button"
					className="rounded bg-white/5 px-2 py-1 text-xs hover:bg-white/10"
					onClick={() => run(() => browserService.forward())}
					disabled={busy}
				>
					→
				</button>
				<button
					type="button"
					className="rounded bg-white/5 px-2 py-1 text-xs hover:bg-white/10"
					onClick={() => run(() => browserService.reload())}
					disabled={busy}
				>
					↻
				</button>
				<input
					value={address}
					onChange={(event) => setAddress(event.target.value)}
					onKeyDown={(event) => {
						if (event.key === "Enter") void navigate();
					}}
					className="min-w-0 flex-1 rounded bg-black/25 px-2 py-1 text-xs outline-none ring-1 ring-white/10 focus:ring-[#b9a3ff]"
					aria-label="Browser address"
				/>
				<button
					type="button"
					className="rounded bg-[#b9a3ff] px-2 py-1 text-xs text-[#17121f] disabled:opacity-50"
					onClick={navigate}
					disabled={busy}
				>
					Go
				</button>
			</div>
			<div className="flex items-center gap-2 border-b border-white/10 px-3 py-2 text-[11px] text-white/60">
				<span className="truncate">
					{observation?.title || "Real browser session"}
				</span>
				<button
					type="button"
					className="ml-auto rounded border border-white/10 px-2 py-1 hover:bg-white/10"
					onClick={observe}
					disabled={busy}
				>
					Observe
				</button>
				{observation?.owner === "user" ? (
					<button
						type="button"
						className="rounded border border-[#b9a3ff]/40 px-2 py-1 text-[#cabdff] hover:bg-[#b9a3ff]/10"
						onClick={() => run(() => browserService.resume())}
						disabled={busy}
					>
						Resume Agent
					</button>
				) : (
					<button
						type="button"
						className="rounded border border-white/10 px-2 py-1 hover:bg-white/10"
						onClick={() => run(() => browserService.takeControl())}
						disabled={busy}
					>
						Take Control
					</button>
				)}
			</div>
			{error ? (
				<div className="px-3 py-2 text-[11px] text-red-300">{error}</div>
			) : null}
			<div className="max-h-24 overflow-auto px-3 py-2 text-[10px] leading-4 text-white/35">
				The real Chromium session is visible in its native window. This panel
				controls that same session; it does not render or stream the page.
			</div>
		</section>
	);
}
