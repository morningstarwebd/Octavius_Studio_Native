"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import {
	type BrowserDiagRecord,
	type BrowserDiagSnapshot,
	fetchDiagEvents,
	fetchDiagSnapshot,
} from "./browser-diagnostics";

/**
 * Browser Diagnostics panel.
 *
 * Shows REAL native state (process / CDP / window / visibility / last error)
 * from `octavius_browser_diag_snapshot`, not the Window-menu checkbox, plus
 * the correlated browser+agent event ring. Controls: refresh, copy, export
 * (redacted — native already redacts secrets), subsystem filter, clear view.
 */
export function BrowserDiagnosticsPanel() {
	const [data, setData] = useState<BrowserDiagSnapshot | null>(null);
	const [error, setError] = useState<string | null>(null);
	const [loading, setLoading] = useState(false);
	const [filter, setFilter] = useState<"all" | "browser" | "agent">("all");
	const [query, setQuery] = useState("");

	const refresh = useCallback(async () => {
		setLoading(true);
		setError(null);
		try {
			const snap = await fetchDiagSnapshot();
			if (!snap) {
				setError("Not running in the native shell.");
				setData(null);
				return;
			}
			setData(snap);
		} catch (e) {
			setError(e instanceof Error ? e.message : String(e));
		} finally {
			setLoading(false);
		}
	}, []);

	useEffect(() => {
		void refresh();
	}, [refresh]);

	const events: BrowserDiagRecord[] = useMemo(() => {
		const all = data?.events ?? [];
		return all
			.filter((e) => (filter === "all" ? true : e.subsystem === filter))
			.filter((e) =>
				query.trim() === ""
					? true
					: `${e.event} ${e.launchId} ${e.detail}`
							.toLowerCase()
							.includes(query.toLowerCase()),
			);
	}, [data, filter, query]);

	const copy = useCallback(async () => {
		if (!data) return;
		const text = JSON.stringify(data, null, 2);
		try {
			await navigator.clipboard.writeText(text);
		} catch {
			// Clipboard unavailable (permissions); fall back to console.
			console.log("[browser-diagnostics]", text);
		}
	}, [data]);

	const exportLog = useCallback(async () => {
		const res = await fetchDiagEvents({ limit: 300 });
		const lines = (res?.events ?? events).map(
			(e) =>
				`${e.ts} ${e.level} subsystem=${e.subsystem} event=${e.event} launch_id=${e.launchId} ${e.detail}`,
		);
		const blob = new Blob(
			[
				`# Octavius browser diagnostics export\n# trace: ${data?.tracePath ?? res?.tracePath ?? "unknown"}\n\n${lines.join("\n")}\n`,
			],
			{ type: "text/plain" },
		);
		const url = URL.createObjectURL(blob);
		const a = document.createElement("a");
		a.href = url;
		a.download = "octavius-browser-diagnostics.log";
		a.click();
		URL.revokeObjectURL(url);
	}, [data, events]);

	const s = data?.snapshot;
	const stateLabel = !s
		? "unknown"
		: !s.pid
			? "stopped"
			: s.live && s.visible
				? "visible"
				: s.live
					? "ready"
					: s.hwnd != null
						? "embedding"
						: s.processAlive
							? "starting"
							: "failed";

	return (
		<div data-testid="browser-diagnostics-panel" style={{ padding: 12 }}>
			<div style={{ display: "flex", gap: 8, alignItems: "center" }}>
				<strong>Browser Diagnostics</strong>
				<span data-testid="browser-diag-state">state={stateLabel}</span>
				<button type="button" onClick={() => void refresh()} disabled={loading}>
					{loading ? "Refreshing…" : "Refresh"}
				</button>
				<button type="button" onClick={() => void copy()} disabled={!data}>
					Copy
				</button>
				<button type="button" onClick={() => void exportLog()} disabled={!data}>
					Export
				</button>
				<select
					aria-label="subsystem filter"
					value={filter}
					onChange={(e) =>
						setFilter(e.target.value as "all" | "browser" | "agent")
					}
				>
					<option value="all">all</option>
					<option value="browser">browser</option>
					<option value="agent">agent</option>
				</select>
				<input
					aria-label="filter by text or correlation id"
					placeholder="filter: event / launch_id / text"
					value={query}
					onChange={(e) => setQuery(e.target.value)}
				/>
			</div>
			{error ? <p role="alert">Diagnostics error: {error}</p> : null}
			{s ? (
				<dl data-testid="browser-diag-snapshot">
					<dt>Runtime/exe</dt>
					<dd>{s.exe ?? "—"}</dd>
					<dt>PID / port</dt>
					<dd>
						{s.pid || "—"} / {s.port || "—"} · alive=
						{String(s.processAlive)}
						{s.exitCode != null ? ` exit=${s.exitCode}` : ""}
					</dd>
					<dt>CDP</dt>
					<dd>
						ready={String(s.cdpReady)} version={s.browserVersion ?? "—"}
						{s.cdpError ? ` error=${s.cdpError}` : ""}
					</dd>
					<dt>Window</dt>
					<dd>
						hwnd={s.hwnd != null ? `0x${s.hwnd.toString(16)}` : "—"} visible=
						{String(s.visible)} live={String(s.live)} launch=
						{s.launchId ?? "—"}
					</dd>
					<dt>Profile</dt>
					<dd>{s.profileDir ?? "—"}</dd>
					<dt>Last operation</dt>
					<dd>
						{s.lastEnsureMs}ms ago · gen={s.sessionGeneration}
					</dd>
					<dt>Last failure</dt>
					<dd>{s.lastError ?? data?.lastFailure?.detail ?? "none"}</dd>
					<dt>Trace file</dt>
					<dd>{data?.tracePath ?? "—"}</dd>
				</dl>
			) : (
				<p>No snapshot yet.</p>
			)}
			<ol data-testid="browser-diag-events">
				{events.map((e, i) => (
					<li key={`${e.ts}-${e.event}-${i}`}>
						<code>
							{e.ts} {e.level} {e.subsystem}/{e.event} {e.launchId} {e.detail}
						</code>
					</li>
				))}
			</ol>
		</div>
	);
}
