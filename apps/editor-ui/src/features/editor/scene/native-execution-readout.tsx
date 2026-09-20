"use client";

/**
 * scene/native-execution-readout.tsx — Fix 7's manual-test surface.
 *
 * WHY THIS EXISTS
 * ---------------
 * `native-execution-proof.ts` records which implementation each gated playback
 * surface actually used, but a record nothing displays still leaves the manual
 * test reading it out of a console. This is the readout: the same data, in the
 * monitor strip, next to the `NativePreviewToggle` whose state it explains.
 *
 * It answers the one question the UI could not previously answer — "is the
 * native path actually running, or is everything quietly falling through to
 * TypeScript?" — per surface, with the reason and an invocation count.
 *
 * WHY IT IS NOT A SECOND TOGGLE
 * -----------------------------
 * It does not enable or disable anything except the *recording*, and the
 * recording never changes behaviour (`native-execution-proof.ts` is explicit
 * about that, and a test enforces it). The diagnostic switch is deliberately
 * local to this control so turning the proof on cannot be mistaken for turning
 * the native pipeline on.
 *
 * INERT IN THE BROWSER (I.6)
 * --------------------------
 * Follows `native-preview-toggle.tsx` exactly: `isNativeShell()` is false
 * outside the shell so this renders nothing, and the `clientReady` flag keeps
 * the prerendered HTML and the first client render identical (both empty) so
 * React sees no hydration mismatch. The frozen web DOM is unchanged.
 */

import { useCallback, useEffect, useState } from "react";
import { isNativeShell } from "../bridge/native-event-bridge";
import {
	EXECUTION_SURFACES,
	describeSurface,
	getExecutionProofSnapshot,
	isExecutionProofEnabled,
	resetExecutionProof,
	setExecutionProofEnabled,
	type ExecutionProofSnapshot,
} from "../player/native-execution-proof";
import { NATIVE_BUILD_REV } from "../player/native-preview";

const ACCENT = "#9B73FF";
const IDLE_BG = "#15171D";
const IDLE_BORDER = "rgba(255,255,255,0.065)";
const FAIL = "#E5484D";
const OK = "#46A758";

/** Marks the control in the DOM. Matches the codebase's `data-*` convention. */
export const NATIVE_EXEC_READOUT_ATTR = "data-native-exec-readout" as const;

/** Poll interval. 1 s is far below the ~16 ms frame loop and costs nothing. */
const POLL_MS = 1000;

/** Which tone the summary dot should use, given one snapshot. */
export function proofTone(snapshot: ExecutionProofSnapshot): "off" | "native" | "mixed" | "ts" {
	if (!snapshot.enabled) return "off";
	const paths = Object.values(snapshot.surfaces).map((r) => r.path);
	if (paths.length === 0) return "off";
	// `degraded` (Lock 7) is neither a pass nor a TS takeover — it always reads
	// as "mixed" so a deliberate stand-down is visible, never green.
	if (paths.some((p) => p === "degraded")) return "mixed";
	if (paths.every((p) => p === "native")) return "native";
	if (paths.every((p) => p === "typescript")) return "ts";
	return "mixed";
}

/**
 * One line per surface, suitable for a compact popover. Extracted so the
 * formatting rule (never collapse `unreached` into `typescript`) is testable
 * without a DOM.
 */
export function proofLines(snapshot: ExecutionProofSnapshot): string[] {
	return EXECUTION_SURFACES.map((s) => `${s}: ${describeSurface(snapshot, s)}`);
}

export default function NativeExecutionReadout() {
	const [clientReady, setClientReady] = useState(false);
	useEffect(() => {
		setClientReady(true);
	}, []);

	const [open, setOpen] = useState(false);
	const [snap, setSnap] = useState<ExecutionProofSnapshot | null>(null);

	// Only poll while open: a closed readout must not keep the recording hot,
	// and neither state exists in the browser build anyway.
	useEffect(() => {
		if (!open || !isNativeShell()) return;
		const tick = () => setSnap(getExecutionProofSnapshot());
		tick();
		const id = setInterval(tick, POLL_MS);
		return () => clearInterval(id);
	}, [open]);

	const toggleProof = useCallback(() => {
		setExecutionProofEnabled(!isExecutionProofEnabled());
		setSnap(getExecutionProofSnapshot());
	}, []);

	const clear = useCallback(() => {
		resetExecutionProof();
		setSnap(getExecutionProofSnapshot());
	}, []);

	if (!clientReady || !isNativeShell()) return null;

	const tone = snap ? proofTone(snap) : "off";
	const dot = tone === "native" ? OK : tone === "ts" ? FAIL : tone === "mixed" ? ACCENT : "rgba(255,255,255,0.22)";
	const proofOn = snap?.enabled ?? false;

	return (
		<div className="relative flex-none">
			<button
				type="button"
				onClick={() => setOpen((v) => !v)}
				aria-expanded={open}
				{...{ [NATIVE_EXEC_READOUT_ATTR]: "" }}
				title="Native vs TypeScript execution proof — which implementation each playback surface ran"
				className="flex h-[30px] flex-none items-center gap-1.5 rounded-[7px] px-2.5 text-[11px] font-medium transition-colors focus-visible:outline focus-visible:outline-1 focus-visible:outline-[rgba(155,115,255,0.55)]"
				style={{
					background: proofOn ? "rgba(155,115,255,0.16)" : IDLE_BG,
					border: `1px solid ${proofOn ? "rgba(155,115,255,0.55)" : IDLE_BORDER}`,
					color: proofOn ? "#C9A9FF" : "#96929E",
				}}
			>
				<span
					aria-hidden
					className="h-1.5 w-1.5 flex-none rounded-full"
					style={{ background: dot }}
				/>
				<span>Exec</span>
			</button>

			{open ? (
				<div
					className="absolute right-0 bottom-[36px] z-50 w-[340px] rounded-[9px] p-2.5 text-[11px]"
					style={{ background: "#101116", border: "1px solid rgba(255,255,255,0.08)" }}
				>
					<div className="mb-2 flex items-center justify-between">
						<span style={{ color: "#D7D3DD" }}>Execution proof</span>
						<button
							type="button"
							onClick={toggleProof}
							className="rounded px-1.5 py-0.5 text-[10px]"
							style={{ background: IDLE_BG, border: `1px solid ${IDLE_BORDER}`, color: "#B9B5C1" }}
						>
							{proofOn ? "turn off" : "turn on"}
						</button>
					</div>
					{/* The record is meaningless while the proof is off, and saying so
					    is the point: an empty table must never read as a pass. */}
					<div
						className="mb-2 rounded px-1.5 py-1 text-[10px]"
						style={{ background: proofOn ? "transparent" : "rgba(229,72,77,0.10)", color: proofOn ? "#8B8792" : "#E5A0A2" }}
					>
						{proofOn
							? "Recording. Perform playback/scrub, then read the table."
							: "OFF — nothing is being recorded. This is NOT a pass."}
					</div>
					{/* Wrapped, never truncated. A `degraded` reason ends with the
					    `details.src` the shell had to skip (usually a `blob:` URL), and
					    that tail is the whole point of the line — `truncate` would clip
					    it and turn "the monitor is black because of X" back into "the
					    monitor is black". `title` keeps the untruncated text on hover. */}
					{(snap ? proofLines(snap) : []).map((line) => (
						<div
							key={line}
							className="break-all py-0.5 leading-snug"
							style={{ color: "#B9B5C1" }}
							title={line}
						>
							{line}
						</div>
					))}
					{/* D2 build stamp: tells us EXACTLY what is live in the
					    running window, ending all rebuild doubt. Static text —
					    no behaviour, no store, no shell calls. */}
					<div
						className="break-all py-0.5 leading-snug"
						style={{ color: "#8B8792" }}
						title="Native preview/transport build revision live in this window"
					>
						{`build: ${NATIVE_BUILD_REV}`}
					</div>
					{snap ? (
						<div className="mt-2 flex justify-end">
							<button
								type="button"
								onClick={clear}
								className="rounded px-1.5 py-0.5 text-[10px]"
								style={{ background: IDLE_BG, border: `1px solid ${IDLE_BORDER}`, color: "#B9B5C1" }}
							>
								clear
							</button>
						</div>
					) : null}
				</div>
			) : null}
		</div>
	);
}
