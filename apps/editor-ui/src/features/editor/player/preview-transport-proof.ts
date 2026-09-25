/**
 * player/preview-transport-proof.ts
 *
 * The `preview.transport` verdict, extracted so it is reachable from a test.
 *
 * WHY IT IS NOT INLINE IN THE COMPONENT
 * -------------------------------------
 * `preview.transport` was the last execution-proof surface with no automated
 * coverage. The record lived inside `preview-transport.tsx`, which this repo's
 * `node --test` environment cannot mount, so the only way to exercise it was a
 * GUI run — and a verdict that only a human ever reads is a verdict that
 * silently rots.
 *
 * WHY IT TAKES THE PROMISE INSTEAD OF ISSUING IT
 * ----------------------------------------------
 * The obvious extraction — move the whole gesture here — would move the
 * `driveNativeTransport` / `driveNativeAudio` **call pair** out of the component,
 * and the transport guard (`transport-entrypoint-parity-contract.test.ts`)
 * enforces that those two are called in equal numbers *per file*. So the
 * dispatch stays in the component and only the REPORTING moves: the caller
 * issues the command and hands over the promise. Nothing about which command is
 * sent, or when, changes.
 *
 * WHY THE PROMISE MATTERS AT ALL
 * ------------------------------
 * `isNativeTransportDriving()` returns whether the DRIVER IS INSTALLED — a
 * decision, not an outcome. An IPC round-trip can still reject afterwards (the
 * `SET_PLAYER_REF` class), so recording the decision alone would leave the
 * readout claiming `native` for a seek Rust never saw. The settled promise is
 * what makes the verdict correctable; see `reviseExecution`.
 *
 * WHY BOTH SETTLEMENTS ARE HANDLED
 * --------------------------------
 * Today's caller (`driveNativeTransport`) never rejects — it converts failures
 * into `null`. But this module takes an arbitrary promise, so its contract must
 * be total: a rejection is a settlement too, and letting it escape would both
 * mis-report the gesture as `native` AND raise an unhandled rejection from a
 * diagnostic that is supposed to be inert. The two settlements get distinct
 * reasons, matching the convention already used by the transport driver
 * (`native-invoke-unavailable` vs `native-dispatch-failed`).
 */

import { recordExecution, reviseExecution } from "./native-execution-proof";

/** Which preview gesture is being reported. */
export type PreviewTransportKind = "seek" | "step" | "resume";

/**
 * Report one preview-transport gesture: the decision now, corrected to the
 * outcome if the native dispatch did not actually land.
 *
 * @param kind          the gesture, so the reason strings stay attributable
 * @param nativeDriving whether the native driver is installed (the decision)
 * @param settled       the promise from `driveNativeTransport`; resolves the
 *                      transport on success, or `null` when nothing was sent
 *                      (`invoke` unavailable) or the command failed
 */
export function notePreviewTransport(
	kind: PreviewTransportKind,
	nativeDriving: boolean,
	settled: Promise<unknown>,
): void {
	recordExecution(
		"preview.transport",
		nativeDriving ? "native" : "typescript",
		nativeDriving ? `${kind}-native` : `${kind}-local-fallback`,
	);

	if (!nativeDriving) return;

	// The record above is the DECISION. Correct it if the gesture did not land —
	// otherwise a rejected dispatch leaves the readout claiming `native` for a
	// seek/step Rust never performed, which is the same false green as a frame
	// that silently skipped its media.
	void settled.then(
		(applied) => {
			if (!applied) {
				reviseExecution("preview.transport", "typescript", `native-${kind}-not-confirmed`);
			}
		},
		() => {
			// Rejected, not merely empty: name the difference, because "nothing was
			// sent" and "Rust refused it" need different follow-ups.
			reviseExecution("preview.transport", "typescript", `native-${kind}-dispatch-failed`);
		},
	);
}
