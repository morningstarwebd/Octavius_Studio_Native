/**
 * Live project digest — a compact textual snapshot of editor state injected
 * into the agent's instructions each run (prepareStep), so the model knows the
 * playhead, selection, tracks and recent agent ops without a tool round-trip.
 */
import { engineStore } from "@/features/editor/engine";
import { agentRunHistory, agentSessionUsage } from "./agent-tasks";
import { estimateTokens } from "./model-capabilities";

function fmtTime(ms: number): string {
	const s = Math.floor(ms / 1000);
	const m = Math.floor(s / 60);
	return `${m}:${String(s % 60).padStart(2, "0")}.${String(ms % 1000).padStart(3, "0")}`;
}

export function buildProjectDigest(): string {
	try {
		const s = engineStore.getState() as any;
		const seq = s.sequences?.[s.rootSequenceId];
		const tracks = Object.values(s.tracks ?? {}) as any[];
		const clips = Object.values(s.clips ?? {}) as any[];
		const sorted = [...clips].sort(
			(a, b) => (a.display?.from ?? 0) - (b.display?.from ?? 0),
		);
		const playhead = s.ui?.playheadTime ?? 0;
		const selection = (s.ui?.selection ?? []) as string[];

		const trackLines = (tracks as any[])
			.sort((a, b) => (a.order ?? 0) - (b.order ?? 0))
			.map((t) => {
				const tc = sorted.filter((c) => c.trackId === t.id);
				const span = tc.length
					? `${fmtTime(tc[0].display?.from ?? 0)}→${fmtTime(tc[tc.length - 1].display?.to ?? 0)}`
					: "empty";
				const flags = [
					t.muted ? "muted" : "",
					t.locked ? "locked" : "",
					t.hidden ? "hidden" : "",
				]
					.filter(Boolean)
					.join(",");
				return `- ${t.name ?? t.id} (${t.type}${t.group ? `/${t.group}` : ""}) ${tc.length} clips ${span}${flags ? ` [${flags}]` : ""}`;
			});

		const sel = selection
			.map((id) => (s.clips as any)[id])
			.filter(Boolean)
			.map(
				(c: any) =>
					`"${c.name ?? c.id}" (${c.type}, ${fmtTime(c.display?.from ?? 0)}→${fmtTime(c.display?.to ?? 0)})`,
			);

		const lastRuns = agentRunHistory()
			.slice(-4)
			.map((r) => {
				const ops = r.taskIds.length ? "" : "";
				return `- "${r.request.slice(0, 60)}" → ${r.status}${ops}`;
			});

		const lines = [
			`PLAYHEAD ${fmtTime(playhead)} | SELECTION ${sel.length ? sel.join("; ") : "none"} | RES ${seq?.canvas?.width ?? "?"}×${seq?.canvas?.height ?? "?"} @${seq?.fps ?? "?"}fps | ${clips.length} clips, ${(s.uploads ?? []).length ?? Object.keys(s.uploads ?? {}).length} media`,
			...trackLines,
			lastRuns.length ? `RECENT AGENT RUNS:\n${lastRuns.join("\n")}` : "",
			`session usage: ${agentSessionUsage().inputTokens}in/${agentSessionUsage().outputTokens}out tokens`,
		].filter(Boolean);

		return lines.join("\n");
	} catch {
		return "(project digest unavailable)";
	}
}

export function digestTokenCost(): number {
	return estimateTokens(buildProjectDigest());
}
