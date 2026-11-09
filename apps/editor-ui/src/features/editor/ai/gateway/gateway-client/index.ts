// Split module entry point (mechanical restructure — public API unchanged).
/**
 * gateway-client.ts — typed Tauri IPC for the Rust AI Gateway.
 *
 * Zero-dependency (no `@tauri-apps/api`): streaming rides a Channel-compatible
 * callback id registered through the same `window.__TAURI_INTERNALS__` surface
 * documented in `bridge/native-event-bridge.ts`. The id is sent as the
 * `"__CHANNEL__:<id>"` string Tauri's `Channel` arg deserializer expects.
 *
 * Wire protocol (tauri/src/ipc/channel.rs `channel_on`): Rust does NOT invoke
 * the callback with the event directly. Each `send` arrives as the envelope
 * `{ message: <event JSON>, index: N }` (deliveries may land out of order),
 * and channel close arrives as `{ end: true, index: N }`. The real
 * `GatewayEvent` lives at `envelope.message` — casting the envelope itself
 * as the event yields `type === undefined` for EVERY production event, which
 * is exactly how all live streams used to end in AI_EMPTY_RESPONSE while
 * stub-transport tests stayed green. `registerChannel` unwraps + reorders;
 * see `createChannelReceiver`.
 *
 * Off-shell every entry point returns `null` (same convention as
 * `invokeNative`), so the web build and unit tests never touch IPC.
 * For tests, inject a stub {@link GatewayTransport}.
 */
export {
	nativeTransport,
	createChannelReceiver,
	normalizeGatewayEvent,
	randomStreamId,
	gatewayStatus,
	gatewayConfigure,
	gatewayActivateProvider,
	gatewayClear,
	gatewayGenerate,
	graceQuietMs,
	graceMaxMs,
	__setGraceTimingsForTests,
} from "./part_01";
export type {
	GatewayEvent,
	GatewayChatBody,
	GatewayLlmResponse,
	GatewayConnectionTest,
	GatewayAgentProbeSteps,
	GatewayAgentProbeReport,
	GatewayStatus,
	GatewayTransport,
	GatewayStreamHandle,
} from "./part_01";
export {
	gatewayStream,
	gatewayDiscover,
	gatewayTest,
	gatewayAgentProbe,
} from "./part_02";
