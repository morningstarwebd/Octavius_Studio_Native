import { create } from "zustand";
import {
	type GatewayStatus,
	type GatewayTransport,
	gatewayActivateProvider,
	gatewayClear,
	gatewayConfigure,
	gatewayStatus,
	nativeTransport,
} from "../gateway/gateway-client";
import { redactSecrets, safeError } from "../security/credentials";
import {
	type AIConnectionConfig,
	type AIProviderId,
	PROVIDER_PRESETS,
	coerceConnectionToPreset,
	validateProviderSnapshot,
} from "../types";

/**
 * Connection + vault-status store. Holds NO credential material: `connection`
 * describes provider/model/endpoint only. API keys are submitted write-only
 * to the Rust vault via {@link submitKey} (a transient call argument, never
 * stored) and can never be read back.
 *
 * Deliberately NOT persisted (no zustand `persist`, no localStorage, no
 * IndexedDB). On reload the vault session is empty unless the user opted
 * into OS-store persistence ("Remember on this PC").
 *
 * There is deliberately NO tool/capability state here. Agent X is always an
 * agent: the registry is built unconditionally and model capability (probed
 * automatically, cached per provider+model) decides whether tool calling can
 * actually occur. The user never configures the agent's internals.
 */
interface AIStoreState {
	connection: AIConnectionConfig | null;
	/** Last known vault status (connected / provider / model / persisted). */
	gateway: GatewayStatus | null;
	/**
	 * A vault mutation (submit/activate/forget) is in flight. This is NOT the
	 * run lifecycle — the run authority is `AgentRun` (see ai/runtime/agent-run.ts)
	 * and the panel busy signal is `isAgentBusy()`. Renamed from `busy` because
	 * the names collided.
	 */
	vaultBusy: boolean;
	lastError: string | null;
	setConnection: (cfg: AIConnectionConfig | null) => void;
	clearConnection: () => void;
	/**
	 * Submit a credential to the vault and, on success, remember the
	 * (keyless) connection. The key is a transient argument â€” it is never
	 * written into the store. Returns `{ ok: false, error }` instead of
	 * throwing so the settings UI can toast the reason.
	 */
	submitKey: (args: {
		id: AIConnectionConfig["id"];
		label: string;
		baseUrl: string;
		model: string;
		apiKey: string;
		persist: boolean;
		transport?: GatewayTransport;
	}) => Promise<{ ok: boolean; error?: string }>;
	/** Re-read vault status (e.g. on dialog open). */
	refreshGateway: (transport?: GatewayTransport) => Promise<void>;
	/**
	 * P0-C: switch the active provider/model by activating its stored
	 * credential in the Rust vault. The vault is authoritative: on success
	 * the keyless connection follows the vault status; on
	 * `AI_PROVIDER_CREDENTIAL_REQUIRED` (or an unreachable gateway) the
	 * existing connection is left untouched so the UI can never disagree
	 * with the vault. Returns `{ ok: false, error }` instead of throwing.
	 */
	activateProvider: (
		args: {
			id: AIConnectionConfig["id"];
			label: string;
			baseUrl: string;
			model: string;
			transport?: GatewayTransport;
		},
		transport?: GatewayTransport,
	) => Promise<{ ok: boolean; error?: string }>;
	/**
	 * Boot restore: refresh vault status; if a persisted credential exists
	 * (Remember was checked) and no connection is set, rebuild the keyless
	 * connection descriptor from the preset so the UI shows Connected
	 * without re-entry. The secret itself stays in Rust (lazy load on first
	 * use). Returns true when a connection was restored.
	 */
	restorePersisted: (transport?: GatewayTransport) => Promise<boolean>;
	/** Drop the session credential (and optionally the OS-stored entry). */
	forgetKey: (
		wipeVault: boolean,
		transport?: GatewayTransport,
	) => Promise<void>;
}

export type { AIConnectionConfig };

function toErrorMessage(err: unknown): string {
	const raw = err instanceof Error ? err.message : String(err);
	return redactSecrets(raw).slice(0, 300);
}

export const useAIStore = create<AIStoreState>((set, get) => ({
	connection: null,
	gateway: null,
	vaultBusy: false,
	lastError: null,
	setConnection: (cfg) => {
		if (!cfg) {
			set({ connection: null });
			return;
		}
		// Layer 2: the store never persists an invalid (providerId, baseUrl)
		// tuple. Repairable presets self-heal to their canonical endpoint;
		// unrepairable descriptors are refused so the UI can never disagree
		// with the gateway (which would reject them as AI_BASE_URL_MISMATCH).
		const coerced = coerceConnectionToPreset(cfg);
		if (!coerced) {
			set({
				lastError:
					validateProviderSnapshot(cfg.id, cfg.baseUrl)?.message ??
					"AI_CONFIGURATION_ERROR: invalid provider configuration.",
			});
			return;
		}
		if (coerced.repaired) {
			set({
				lastError: `Stale endpoint reset: ${cfg.id} now uses ${coerced.connection.baseUrl}.`,
			});
		}
		set({ connection: coerced.connection });
	},
	clearConnection: () => set({ connection: null }),
	submitKey: async (args) => {
		// Layer 2: reject a poisoned pair before the key ever leaves for the
		// vault â€” otherwise a valid key is stored under one provider id while
		// every later request fails as AI_BASE_URL_MISMATCH.
		const snapshotError = validateProviderSnapshot(args.id, args.baseUrl);
		if (snapshotError) {
			set({ vaultBusy: false, lastError: snapshotError.message });
			return { ok: false, error: snapshotError.message };
		}
		const transport = args.transport ?? nativeTransport;
		set({ vaultBusy: true, lastError: null });
		try {
			const result = gatewayConfigure(
				args.id,
				args.model,
				args.apiKey,
				args.persist,
				transport,
			);
			if (!result) {
				const error =
					"Native AI gateway is unavailable (not running under Tauri).";
				set({ vaultBusy: false, lastError: error });
				return { ok: false, error };
			}
			const status = await result;
			set({
				connection: {
					id: args.id,
					label: args.label,
					baseUrl: args.baseUrl,
					model: status.model ?? args.model,
				},
				gateway: status,
				vaultBusy: false,
			});
			return { ok: true };
		} catch (err) {
			safeError("ai-store", err);
			const error = toErrorMessage(err);
			set({ vaultBusy: false, lastError: error });
			return { ok: false, error };
		}
	},
	refreshGateway: async (transport) => {
		const result = gatewayStatus(transport ?? nativeTransport);
		if (!result) {
			set({ gateway: null });
			return;
		}
		try {
			set({ gateway: await result });
		} catch (err) {
			safeError("ai-store", err);
			set({ gateway: null });
		}
	},
	activateProvider: async (args, transport) => {
		// Layer 2 (same invariant as submitKey): never record a mismatched
		// descriptor; the vault is authoritative and the gateway re-enforces.
		const snapshotError = validateProviderSnapshot(args.id, args.baseUrl);
		if (snapshotError) {
			set({ vaultBusy: false, lastError: snapshotError.message });
			return { ok: false, error: snapshotError.message };
		}
		const t = transport ?? args.transport ?? nativeTransport;
		set({ vaultBusy: true, lastError: null });
		try {
			const result = gatewayActivateProvider(args.id, args.model, t);
			if (!result) {
				const error =
					"Native AI gateway is unavailable (not running under Tauri).";
				set({ vaultBusy: false, lastError: error });
				return { ok: false, error };
			}
			const status = await result;
			set({
				connection: {
					id: args.id,
					label: args.label,
					baseUrl: args.baseUrl,
					model: status.model ?? args.model,
				},
				gateway: status,
				vaultBusy: false,
			});
			return { ok: true };
		} catch (err) {
			safeError("ai-store", err);
			const error = toErrorMessage(err);
			set({ vaultBusy: false, lastError: error });
			return { ok: false, error };
		}
	},
	restorePersisted: async (transport) => {
		await get().refreshGateway(transport);
		const { gateway, connection } = get();
		if (
			connection ||
			!gateway?.connected ||
			!gateway.provider ||
			!gateway.model
		) {
			return false;
		}
		const preset = PROVIDER_PRESETS[gateway.provider as AIProviderId];
		if (!preset) return false;
		set({
			connection: {
				id: preset.id,
				label: preset.label,
				baseUrl: preset.defaultBaseUrl,
				model: gateway.model,
				transport: preset.transport,
			},
		});
		return true;
	},
	forgetKey: async (wipeVault, transport) => {
		const t = transport ?? nativeTransport;
		set({ vaultBusy: true });
		try {
			await gatewayClear(wipeVault, t)?.catch(() => undefined);
		} catch (err) {
			safeError("ai-store", err);
		}
		set({
			vaultBusy: false,
			// P2-13: drop the connection descriptor too. Keeping it left the
			// panel showing Connected (hasConnection = Boolean(connection))
			// with no credential in the vault, so sends failed downstream
			// as AI_NOT_CONFIGURED instead of prompting to configure.
			connection: null,
			gateway: {
				connected: false,
				provider: null,
				model: null,
				persisted: false,
			},
		});
	},
}));

export function getAIConnection(): AIConnectionConfig | null {
	return useAIStore.getState().connection;
}
