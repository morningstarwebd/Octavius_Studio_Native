/**
 * bridge/native-authority.ts
 *
 * Rust is the sole writer of project state. There is no selectable mode and no
 * page-controlled override — the packaged app always runs with a Tauri host.
 *
 * The local TS leg is still applied first, but only as an optimistic preview:
 * the UI cannot wait for an IPC round trip on every keystroke, so it paints
 * immediately, contributes no history entry, and is superseded by Rust truth
 * at the next hydrate boundary.
 *
 * The one case where Rust is not the writer is a process with no Tauri host at
 * all (unit tests, or the dev server opened directly in a browser). That is a
 * degraded fallback, not a product mode: with no Rust writer the local store
 * must keep its own undo history instead of pretending to be mirrored.
 */

import { isNativeShell } from "./native-event-bridge";

/** True when Rust is the single writer of record. */
export function isNativeAuthority(): boolean {
	return isNativeShell();
}
