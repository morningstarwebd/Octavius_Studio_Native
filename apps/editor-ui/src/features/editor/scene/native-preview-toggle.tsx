"use client";

/**
 * scene/native-preview-toggle.tsx — the native preview control (GATE 1.4).
 *
 * THE USER-FACING HALF OF GATE 1.4
 * --------------------------------
 * `octavius_preview_config` is the only way the native render loop ever streams
 * (there is no compiled-in "on"), and `native-preview-driver.ts` made it
 * callable. Until this file existed nothing called it, so the toggle the gate
 * requires was reachable only from tests. This is the control.
 *
 * WHY IT LIVES IN THE MONITOR STRIP (recorded I.6 decision, 2026-09-18)
 * ---------------------------------------------------------------------
 * The placement was an explicit decision, not a guess: the strip's VIEW zone is
 * where "what the monitor shows" already lives (`GuidesPopover`, `ScaleControl`),
 * and this switch changes exactly that — which pipeline paints the program
 * monitor. The menu bar was the alternative; the strip won because the parity
 * protocol needs the switch next to the picture it changes.
 *
 * INERT IN THE BROWSER (I.6)
 * --------------------------
 * `isNativeShell()` is false outside the shell, so this renders **nothing** and
 * the frozen web DOM is unchanged. That is proven by a test, not asserted here.
 *
 * HYDRATION
 * ---------
 * `isNativeShell()` reads `window.__TAURI_INTERNALS__`. The editor is
 * prerendered, so a server render reports "no shell" — and if the first *client*
 * render in the shell disagreed, React would report a hydration mismatch. The
 * `clientReady` flag keeps the server HTML and the first client render identical
 * (both empty) and reveals the control on the following pass. This is why
 * availability is NOT read during the initial render.
 *
 * WHY THE DECISION IS A SEPARATE FUNCTION
 * ---------------------------------------
 * `renderToStaticMarkup` does not run effects, so the mount gate above makes the
 * painted state unreachable from a DOM-free test. Rather than assert nothing,
 * the part that can be wrong is extracted and tested directly: the rule that the
 * control mirrors **what the shell stored**, not what was asked for, and that a
 * rejected command leaves it exactly where it was (I.3 — no silent success).
 */

import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { isNativeShell } from "../bridge/native-event-bridge";
import {
	NATIVE_BUILD_REV,
	clearNativePreviewImage,
	isNativePreviewGateOpen,
	setNativePreviewGate,
	subscribeNativePreviewChange,
} from "../player/native-preview";
import {
	adoptNativePreviewDefaultDetailed,
	setNativePreviewEnabled,
} from "../player/native-preview-driver";
import { refreshNativePreviewNow } from "../player/native-preview-scrub";
import { getNativeTransport } from "../player/native-transport";
import { dbg } from "../utils/debug-logger";

const ACCENT = "#9B73FF";
const IDLE_BG = "#15171D";
const IDLE_BORDER = "rgba(255,255,255,0.065)";

/**
 * Adoption retry backoff (issue 10). A probe the shell never answered used to
 * be swallowed as "off", leaving the control parked on a state nobody
 * confirmed while the loop streamed. The first retry is after a second; the
 * gap doubles to the cap and stays there for as long as the control is
 * mounted — a shell that comes up late is still adopted.
 */
const ADOPT_RETRY_BASE_MS = 1_000;
const ADOPT_RETRY_MAX_MS = 15_000;

/** Marks the control in the DOM. Matches the codebase's `data-*` convention. */
export const NATIVE_PREVIEW_TOGGLE_ATTR = "data-native-preview-toggle" as const;

/** What the control should show after one attempt. */
export interface NativePreviewToggleOutcome {
	/** The state to display — taken from the shell, never from the request. */
	enabled: boolean;
	/** Whether the last attempt was rejected, so the dot can say so. */
	failed: boolean;
}

/** The command call, injectable so the decision can be tested without a shell. */
export type NativePreviewApply = (
	enabled: boolean,
) => Promise<{ enabled: boolean } | null>;

/** The immediate-paint call, injectable for the same reason. */
export type NativePreviewRefresh = () => void;

/** The P1 lifecycle calls, injectable for the same reason. */
export type NativePreviewGate = (open: boolean) => void;
export type NativePreviewClear = () => void;

/**
 * Decide the next control state from one toggle attempt.
 *
 * Four rules that are easy to get wrong and invisible when they are:
 *   - the displayed state comes from the shell's answer, so a command that
 *     resolved with `enabled: false` (or with no shell at all) does not light
 *     the control up;
 *   - a rejection keeps the previous state and reports the failure, instead of
 *     optimistically showing "on" for a loop that never started;
 *   - turning it **on** opens the paint gate and immediately asks for a
 *     frame, because the stream only runs while *playing* — without this,
 *     enabling the preview while paused would show nothing at all until the
 *     user pressed play, which reads as a broken switch;
 *   - turning it **off** closes the gate and drops the cached pixels (P1).
 *     The mirror keeps the last frame until a new one arrives, so without
 *     this a stale — possibly black — frame would keep covering the web
 *     monitor after Native OFF, clearable only by a reload.
 */
export async function applyNativePreviewToggle(
	current: boolean,
	apply: NativePreviewApply = setNativePreviewEnabled,
	refresh: NativePreviewRefresh = refreshNativePreviewNow,
	gate: NativePreviewGate = setNativePreviewGate,
	clear: NativePreviewClear = clearNativePreviewImage,
	isPlaying: () => boolean = () => false,
): Promise<NativePreviewToggleOutcome> {
	try {
		const applied = await apply(!current);
		const enabled = applied?.enabled ?? false;
		// D1: shell-only console trace (proof or not) — the toggle outcome is
		// the first native fact of every preview session.
		if (isNativeShell()) {
			console.log(
				`[octavius-diag ${NATIVE_BUILD_REV}] preview toggle ${current} -> ${enabled}`,
			);
		}
		if (enabled) {
			gate(true);
			if (!isPlaying()) refresh();
		} else {
			// Gate-close already drops the pixels atomically; the explicit
			// clear documents the invariant at the call site (OFF = no
			// pixels) and covers a gate implementation that ever stops
			// clearing on close.
			gate(false);
			clear();
		}
		return { enabled, failed: false };
	} catch (err) {
		// `"render"` because this switches the render pipeline; there is no
		// `"native"` debug category and adding one would widen a frozen type
		// union for a single call site.
		dbg("render", "native preview toggle failed", { error: String(err) });
		return { enabled: current, failed: true };
	}
}

export default function NativePreviewToggle() {
	// Client-only availability. See HYDRATION above — do not fold this into the
	// render body.
	const [clientReady, setClientReady] = useState(false);
	useEffect(() => {
		setClientReady(true);
	}, []);

	// What the control shows comes from the GATE, not a local copy of it.
	// `applyNativePreviewToggle` moves the gate only after the shell has
	// answered — and never on a rejection — so this stays truthful even when
	// another call site flips it (the surface's "Enable preview" button, a
	// retrying adoption probe): one source of truth, no drift between two
	// booleans that are supposed to be the same fact (I.1).
	const enabled = useSyncExternalStore(
		subscribeNativePreviewChange,
		isNativePreviewGateOpen,
		isNativePreviewGateOpen,
	);
	const [busy, setBusy] = useState(false);
	const [failed, setFailed] = useState(false);

	// Adopt the shell's default on mount. Lock 6: the default is a Rust policy
	// (`preview_default.rs`). It was off during the migration, and is ON now that
	// Phase 5 removed the Remotion fallback — but the GATE 2 parity proof is
	// still outstanding, which is why the toggle still exists as a recovery
	// control. Reading the policy here means the control paints the shell's real
	// state instead of assuming a value, so a future change needs no edit here.
	useEffect(() => {
		if (!isNativeShell()) return;
		let cancelled = false;
		let attempt = 0;
		let timer: ReturnType<typeof setTimeout> | undefined;
		const adopt = (): void => {
			void adoptNativePreviewDefaultDetailed()
				.then(({ enabled: shellEnabled, fromShell }) => {
					if (cancelled) return;
					// P1: the gate lives in the mirror (the driver is pinned to
					// bridge-only imports), so the toggle — the single
					// orchestrator — syncs it here too. The gate is also what the
					// control DISPLAYS (derived above), so this is the paint.
					setNativePreviewGate(shellEnabled);
					// An adopted OFF (or a probe failure that keeps a previous
					// OFF) must also mean no stale pixels on screen.
					if (!shellEnabled) {
						clearNativePreviewImage();
					} else if ((getNativeTransport()?.playing ?? false) === false) {
						// The native render worker only streams while the transport
						// is PLAYING (lib.rs `render_worker_main`), so on a fresh
						// launch — enabled, paused, nothing ever played — no frame
						// is produced and the surface sits on "Waiting for native
						// preview…" forever. One on-demand frame settles it; from
						// then on the playhead drag, the ruler, the project-revision
						// path and playback all keep it fresh.
						refreshNativePreviewNow();
					}
					// Issue 10: a probe no shell answered is not an answer. Keep
					// asking with bounded backoff instead of parking the control
					// on a state nobody confirmed.
					if (!fromShell) {
						timer = setTimeout(
							adopt,
							Math.min(ADOPT_RETRY_BASE_MS * 2 ** attempt, ADOPT_RETRY_MAX_MS),
						);
						attempt += 1;
					}
				})
				.catch(() => {
					/* the detailed probe never rejects — belt and braces */
				});
		};
		adopt();
		return () => {
			cancelled = true;
			if (timer !== undefined) clearTimeout(timer);
		};
	}, []);

	const toggle = useCallback(async () => {
		setBusy(true);
		try {
			// The gate sync already happened inside the orchestrator (it is the
			// displayed state); only the failure flag is this component's own.
			const outcome = await applyNativePreviewToggle(
				enabled,
				undefined,
				undefined,
				undefined,
				undefined,
				() => getNativeTransport()?.playing ?? false,
			);
			setFailed(outcome.failed);
		} finally {
			setBusy(false);
		}
	}, [enabled]);

	if (!clientReady || !isNativeShell()) return null;

	const label = failed
		? "Native preview — the shell rejected the last change"
		: enabled
			? "Native preview ON — the monitor shows the Rust render pipeline"
			: "Native preview OFF — the monitor shows the web renderer";

	return (
		<button
			type="button"
			onClick={toggle}
			disabled={busy}
			aria-pressed={enabled}
			{...{ [NATIVE_PREVIEW_TOGGLE_ATTR]: "" }}
			title={label}
			className="flex h-[30px] flex-none items-center gap-1.5 rounded-[7px] px-2.5 text-[11px] font-medium transition-colors focus-visible:outline focus-visible:outline-1 focus-visible:outline-[rgba(155,115,255,0.55)] disabled:opacity-60"
			style={{
				background: enabled ? "rgba(155,115,255,0.16)" : IDLE_BG,
				border: `1px solid ${enabled ? "rgba(155,115,255,0.55)" : IDLE_BORDER}`,
				color: enabled ? "#C9A9FF" : "#96929E",
			}}
		>
			{/* State dot, not decoration — the label alone does not change. */}
			<span
				aria-hidden
				className="h-1.5 w-1.5 flex-none rounded-full"
				style={{
					background: failed
						? "#E5484D"
						: enabled
							? ACCENT
							: "rgba(255,255,255,0.22)",
				}}
			/>
			<span>Native</span>
		</button>
	);
}
