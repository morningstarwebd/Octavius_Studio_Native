"use client";

import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import { gatewayDiscover, gatewayTest } from "../gateway/gateway-client";
import { probeAgentPath, type AgentProbeResult } from "../provider-registry";
import { useAIStore } from "../store/ai-store";
import { type AIProviderId, PROVIDER_LIST, PROVIDER_PRESETS } from "../types";

interface AISettingsDialogProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
}

/**
 * Phase 4: the API key field is WRITE-ONLY. The typed key is submitted
 * straight to the Rust vault (`gatewayConfigure`) and the field is cleared
 * immediately — the UI never reads the credential back, and the store never
 * holds it. What the UI knows: provider, model, connected, persisted.
 */
export function AISettingsDialog({
	open,
	onOpenChange,
}: AISettingsDialogProps) {
	const connection = useAIStore((s) => s.connection);
	const gateway = useAIStore((s) => s.gateway);
	const busy = useAIStore((s) => s.busy);
	const sendTools = useAIStore((s) => s.sendTools);
	const setSendTools = useAIStore((s) => s.setSendTools);

	const [providerId, setProviderId] = useState<AIProviderId>("opencode");
	const [baseUrl, setBaseUrl] = useState("");
	const [apiKey, setApiKey] = useState("");
	const [remember, setRemember] = useState(false);
	const [changingKey, setChangingKey] = useState(false);
	const [model, setModel] = useState("");
	const [modelOptions, setModelOptions] = useState<string[]>([]);
	const [modelQuery, setModelQuery] = useState("");
	const [testing, setTesting] = useState(false);
	const [probing, setProbing] = useState(false);
	const [probeResult, setProbeResult] = useState<AgentProbeResult | null>(null);
	const [discovering, setDiscovering] = useState(false);
	const [showAdvanced, setShowAdvanced] = useState(false);

	const preset = PROVIDER_PRESETS[providerId];
	const isCustom = providerId === "custom";
	const vaultConnected = Boolean(gateway?.connected);

	const filteredModelOptions = useMemo(() => {
		const q = modelQuery.trim().toLowerCase();
		if (!q) return modelOptions;
		return modelOptions.filter((m) => m.toLowerCase().includes(q));
	}, [modelOptions, modelQuery]);

	// Sync local form from the stored (keyless) connection when the dialog opens.
	useEffect(() => {
		if (!open) return;
		const cfg = connection;
		const id = (cfg?.id ?? "opencode") as AIProviderId;
		setProviderId(id);
		const p = PROVIDER_PRESETS[id];
		setBaseUrl(cfg?.baseUrl ?? p.defaultBaseUrl);
		setApiKey("");
		setChangingKey(false);
		setModel(cfg?.model ?? p.defaultModel ?? "");
		setModelOptions([]);
		setModelQuery("");
		setShowAdvanced(id === "custom");
		void useAIStore
			.getState()
			.refreshGateway()
			.then(() => {
				const status = useAIStore.getState().gateway;
				setRemember(Boolean(status?.persisted));
				// Auto-populate the model list when the vault already holds a
				// credential — no key needed in JS for this anymore.
				if (status?.connected && p.supportsModelDiscovery) {
					void discoverModels({
						baseOverride: cfg?.baseUrl ?? p.defaultBaseUrl,
					});
				}
			});
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [open]);

	const onProviderChange = (id: AIProviderId) => {
		setProviderId(id);
		const p = PROVIDER_PRESETS[id];
		setBaseUrl(p.defaultBaseUrl);
		setApiKey("");
		setChangingKey(false);
		setModel(p.defaultModel ?? "");
		setModelOptions([]);
		setModelQuery("");
		setShowAdvanced(id === "custom");
	};

	/**
	 * Ensure the vault holds a credential, submitting the typed key if present.
	 *
	 * Two things this deliberately does NOT do:
	 * 1. It never runs from the key field's `onBlur`. Blur fires on
	 *    mousedown of the "Remember" checkbox, i.e. BEFORE its onChange — so a
	 *    blur-driven submit always used the pre-tick `remember` value, wrote
	 *    the key session-only, cleared the field, and made the later Save a
	 *    no-op. That was the "key vanishes on every restart" bug.
	 * 2. It never clears `apiKey` on a *test/discover* run, so an explicit Save
	 *    can still commit the key with the intended `persist` value.
	 */
	async function ensureVaultKey(): Promise<boolean> {
		if (!apiKey) return vaultConnected;
		const res = await useAIStore.getState().submitKey({
			id: providerId,
			label: preset.label,
			baseUrl,
			model,
			apiKey,
			persist: remember,
		});
		if (!res.ok) {
			toast.error(`Could not save key: ${res.error ?? "vault unavailable."}`);
			return false;
		}
		return true;
	}

	async function discoverModels(opts?: { baseOverride?: string }) {
		const base = opts?.baseOverride ?? baseUrl;
		if (!base) return;
		if (!(await ensureVaultKey())) return;
		setDiscovering(true);
		try {
			const models = await gatewayDiscover(providerId, base);
			if (!models) {
				toast.error(
					"Model discovery failed: native AI gateway is unavailable.",
				);
				return;
			}

			// Show ALL models returned by the provider; allowlist only controls ordering.
			const allow = preset.supportedModels;
			let ordered: string[];
			if (allow && models.length) {
				const allowSet = new Set(allow);
				const inAllow = models.filter((id) => allowSet.has(id));
				const notInAllow = models.filter((id) => !allowSet.has(id));
				const orderedAllow = allow.filter((id) => inAllow.includes(id));
				ordered = [...orderedAllow, ...notInAllow.sort()];
				if (notInAllow.length) {
					toast.info(
						`Found ${notInAllow.length} new model(s) not yet in the curated list — they are shown after the allowlisted ones.`,
					);
				}
			} else {
				ordered = [...models].sort();
			}

			setModelOptions(ordered);
			if (ordered.length) {
				if (!ordered.includes(model)) {
					const fallback =
						preset.defaultModel && ordered.includes(preset.defaultModel)
							? preset.defaultModel
							: ordered[0];
					setModel(fallback);
				}
				if (ordered.length > 1)
					toast.success(`Found ${ordered.length} supported models.`);
			} else {
				toast.info("No models listed — enter the model name manually.");
			}
		} finally {
			setDiscovering(false);
		}
	}

	const onTest = async () => {
		if (!(await ensureVaultKey())) return;
		setTesting(true);
		try {
			const res = await gatewayTest(providerId, model, baseUrl);
			if (!res) {
				toast.error("Connection failed: native AI gateway is unavailable.");
				return;
			}
			if (res.rate_limited) {
				toast.warning(
					res.message ??
						"Connected, but this model is currently rate-limited. Try another model or wait before retrying.",
				);
			} else if (res.ok) {
				toast.success("Connected — the model is responding.");
			} else {
				toast.error(res.message ?? "Connection failed.");
			}
		} catch (e) {
			toast.error(e instanceof Error ? e.message : "Connection failed.");
		} finally {
			setTesting(false);
		}
	};

	const onProbe = async () => {
		if (!(await ensureVaultKey())) return;
		setProbing(true);
		setProbeResult(null);
		try {
			const res = await probeAgentPath({
				id: providerId,
				label: preset.label,
				baseUrl,
				model,
			});
			setProbeResult(res);
			if (res.ok) {
				toast.success(
					`Agent path ready — tool loop verified (${res.latencyMs ?? 0}ms).`,
				);
			} else if (res.rateLimited) {
				toast.warning(res.error ?? "Agent path rate-limited.");
			} else {
				toast.error(res.error ?? "Agent path check failed.");
			}
		} catch (e) {
			toast.error(e instanceof Error ? e.message : "Agent path check failed.");
		} finally {
			setProbing(false);
		}
	};

	const onSave = async () => {
		if (!baseUrl) {
			toast.error("Base URL is required.");
			return;
		}
		if (!model) {
			toast.error("A model name is required.");
			return;
		}
		if (preset.requiresApiKey && !apiKey && !vaultConnected) {
			toast.error(`An API key is required for ${preset.label}.`);
			return;
		}
		if (apiKey) {
			const res = await useAIStore.getState().submitKey({
				id: providerId,
				label: preset.label,
				baseUrl,
				model,
				apiKey,
				persist: remember,
			});
			setApiKey("");
			if (!res.ok) {
				toast.error(`Could not save key: ${res.error ?? "vault unavailable."}`);
				return;
			}
		} else if (remember && vaultConnected && !gateway?.persisted) {
			// Promote the EXISTING session credential to the OS vault without
			// retyping the key. Rust re-uses the in-memory secret (an empty
			// `api_key` + `persist` means "promote"), so the secret still never
			// travels to JS. Without this there was no way to turn on
			// "Remember on this PC" after the key had already been entered.
			const res = await useAIStore.getState().submitKey({
				id: providerId,
				label: preset.label,
				baseUrl,
				model,
				apiKey: "",
				persist: true,
			});
			if (!res.ok) {
				toast.error(
					`Could not save the key to this PC: ${res.error ?? "vault unavailable."}`,
				);
				return;
			}
		} else {
			// No new key typed and nothing to promote: the provider/model may
			// still have CHANGED, so activate the stored credential instead of
			// recording a keyless descriptor (P0-C). If the vault has no key
			// for this provider the connection is left untouched and the user
			// is told to enter one — never a silent desync.
			const res = await useAIStore.getState().activateProvider({
				id: providerId,
				label: preset.label,
				baseUrl,
				model,
			});
			if (!res.ok) {
				toast.error(
					`Could not switch to ${preset.label}: ${res.error ?? "no stored credential"}. Enter its API key to continue.`,
				);
				return;
			}
		}
		toast.success(
			remember
				? "Provider saved (key stored on this PC)."
				: "Provider saved (key kept for this session only).",
		);
		onOpenChange(false);
	};

	const onClear = async () => {
		await useAIStore.getState().forgetKey(true);
		setApiKey("");
		setChangingKey(false);
		toast.info("Provider cleared (session + saved key removed).");
		onOpenChange(false);
	};

	return (
		<Dialog open={open} onOpenChange={onOpenChange}>
			<DialogContent className="border-white/[0.06] bg-[#101014] shadow-2xl sm:max-w-md">
				<DialogHeader>
					<DialogTitle className="text-[15px] font-medium text-[#EAEAEA]">
						AI Provider
					</DialogTitle>
					<DialogDescription className="text-[11px] text-[#6F6F78]">
						Your API key goes straight to the OS-protected vault — the app never
						stores or displays it.
					</DialogDescription>
				</DialogHeader>

				<div className="space-y-4">
					<div className="space-y-1.5">
						<Label className="text-[11px] font-medium text-[#9A9AA3]">
							Provider
						</Label>
						<Select
							value={providerId}
							onValueChange={(v) => onProviderChange(v as AIProviderId)}
						>
							<SelectTrigger className="h-9 bg-[#18181F] text-[13px]">
								<SelectValue />
							</SelectTrigger>
							<SelectContent>
								{PROVIDER_LIST.map((p) => (
									<SelectItem key={p.id} value={p.id} className="text-[13px]">
										{p.label}
									</SelectItem>
								))}
							</SelectContent>
						</Select>
						{preset.hint && (
							<p className="text-[11px] leading-relaxed text-[#6F6F78]">
								{preset.hint}
							</p>
						)}
						{preset.supportedModels && (
							<p className="text-[11px] leading-relaxed text-[#6F6F78]">
								Model list is filtered to {preset.supportedModels.length} models
								this app can actually use.
							</p>
						)}
					</div>

					<div className="space-y-1.5">
						<Label className="text-[11px] font-medium text-[#9A9AA3]">
							API Key
							{preset.requiresApiKey && (
								<span className="text-[#ff8a80]"> *</span>
							)}
						</Label>
						{vaultConnected && !changingKey ? (
							<div className="flex items-center gap-2">
								<div className="h-9 flex-1 rounded-md border border-white/[0.06] bg-[#18181F] px-3 text-[12px] leading-9 text-[#9A9AA3]">
									••••••••••••••••{" "}
									<span className="text-[#6F6F78]">
										(in vault
										{gateway?.persisted
											? ", saved on this PC"
											: ", this session only"}
										)
									</span>
								</div>
								<button
									type="button"
									onClick={() => setChangingKey(true)}
									className="shrink-0 text-[11px] text-[#B9A3FF] hover:underline"
								>
									Change key
								</button>
							</div>
						) : (
							<div className="flex items-center gap-2">
								<Input
									type="password"
									value={apiKey}
									onChange={(e) => setApiKey(e.target.value)}
									onBlur={() => {
										// Discovery only. Never submit the key here:
										// blur fires before the "Remember" checkbox
										// onChange, so submitting from blur would always
										// persist with the stale (unticked) value.
										if (apiKey && baseUrl) {
											toast.info(
												"Paste the key, tick Remember if you want it saved, then Save.",
											);
										}
									}}
									placeholder={
										preset.requiresApiKey
											? "Required — paste your key"
											: "Optional"
									}
									className="h-9 text-[12px]"
								/>
								{preset.keyUrl && (
									<a
										href={preset.keyUrl}
										target="_blank"
										rel="noreferrer"
										className="shrink-0 text-[11px] text-[#B9A3FF] hover:underline"
									>
										Get key
									</a>
								)}
							</div>
						)}
						<label className="flex cursor-pointer items-center gap-2 text-[11px] text-[#9A9AA3]">
							<input
								type="checkbox"
								checked={remember}
								onChange={(e) => setRemember(e.target.checked)}
								className="h-3.5 w-3.5 accent-[#B9A3FF]"
							/>
							Remember on this PC (OS-protected storage, survives restarts)
						</label>
						{vaultConnected && (
							<p className="text-[11px] leading-relaxed text-[#6F6F78]">
								● Connected{gateway?.model ? ` · ${gateway.model}` : ""} — the
								key itself is never shown.
							</p>
						)}
					</div>

					<div className="space-y-1.5">
						<Label className="text-[11px] font-medium text-[#9A9AA3]">
							Model
						</Label>
						{modelOptions.length > 0 ? (
							<div>
								<Input
									value={modelQuery}
									onChange={(e) => setModelQuery(e.target.value)}
									placeholder={`Search ${modelOptions.length} models…`}
									aria-label="Search models"
									className="h-9 text-[12px]"
								/>
								<div className="mt-1.5 max-h-40 overflow-auto rounded-md border border-white/[0.06] bg-[#18181F]">
									{filteredModelOptions.map((m) => {
										const selected = m === model;
										return (
											<button
												key={m}
												type="button"
												onClick={() => setModel(m)}
												className={`flex w-full items-center gap-2 px-2.5 py-1.5 text-left text-[12px] hover:bg-white/[0.04] ${
													selected
														? "bg-white/[0.06] text-[#F4F2FA]"
														: "text-[#C7C7CF]"
												}`}
											>
												<span className="flex-1 truncate">{m}</span>
												{selected && (
													<span className="shrink-0 text-[10px] text-[#A5A1B5]">
														current
													</span>
												)}
											</button>
										);
									})}
									{filteredModelOptions.length === 0 && (
										<div className="px-2.5 py-2 text-[11px] text-[#6F6F78]">
											No models match —{" "}
											<button
												type="button"
												onClick={() => setModel(modelQuery.trim())}
												disabled={!modelQuery.trim()}
												className="text-[#B9A3FF] hover:underline disabled:opacity-50"
											>
												use “{modelQuery.trim()}” anyway
											</button>
										</div>
									)}
								</div>
								{model ? (
									<div className="mt-1 truncate text-[11px] text-[#6F6F78]">
										Selected: {model}
									</div>
								) : null}
							</div>
						) : (
							<Input
								value={model}
								onChange={(e) => setModel(e.target.value)}
								placeholder="e.g. glm-5.2, big-pickle"
								className="h-9 text-[12px]"
							/>
						)}
						<button
							type="button"
							onClick={() => void discoverModels()}
							disabled={discovering}
							className="text-[11px] text-[#B9A3FF] hover:underline disabled:opacity-50"
						>
							{discovering ? "Discovering…" : "Discover models"}
						</button>
					</div>

					{isCustom || showAdvanced ? (
						<div className="space-y-1.5">
							<Label className="text-[11px] font-medium text-[#9A9AA3]">
								Base URL
							</Label>
							<Input
								value={baseUrl}
								onChange={(e) => setBaseUrl(e.target.value)}
								placeholder="https://…/v1"
								className="h-9 text-[12px]"
							/>
						</div>
					) : (
						<button
							type="button"
							className="text-[11px] text-[#6F6F78] hover:text-[#EAEAEA]"
							onClick={() => setShowAdvanced(true)}
						>
							Advanced: override base URL
						</button>
					)}
					<label className="flex cursor-pointer items-start gap-2 text-[11px] text-[#9A9AA3]">
						<input
							type="checkbox"
							checked={sendTools}
							onChange={(e) => setSendTools(e.target.checked)}
							className="mt-0.5 h-3.5 w-3.5 accent-[#B9A3FF]"
						/>
						<span>
							Send editor tools to the model
							<span className="block text-[10.5px] text-[#6F6F78]">
								On: Agent X can edit the timeline (~150 tool schemas). Off: chat
								only. Free models often stall on the full tool set — turn this
								off to check whether the model works at all.
							</span>
						</span>
					</label>
				</div>

				{probeResult ? (
					<div className="rounded-md border border-white/[0.06] bg-white/[0.02] px-3 py-2 text-[11px] leading-5 text-[#9A9AA3]">
						<div className="font-medium text-[#EAEAEA]">
							{probeResult.ok
								? `Agent path ready (${probeResult.latencyMs ?? 0}ms)`
								: (probeResult.error ?? "Agent path check failed.")}
						</div>
						{probeResult.steps ? (
							<ul className="mt-1 space-y-0.5">
								{(
									[
										["stream", "Stream"],
										["tool_call", "Tool call"],
										["tool_exec", "Tool execution"],
										["round_trip", "Tool-result round-trip"],
										["final_text", "Final response"],
									] as const
								).map(([key, label]) => (
									<li key={key}>
										{probeResult.steps?.[key] ? "✓" : "✗"} {label}
									</li>
								))}
							</ul>
						) : null}
					</div>
				) : null}

				<DialogFooter className="gap-2">
					<Button
						variant="ghost"
						size="sm"
						onClick={() => void onClear()}
						disabled={busy}
						className="text-[12px]"
					>
						Clear
					</Button>
					<Button
						variant="outline"
						size="sm"
						onClick={() => void onTest()}
						disabled={testing || probing || busy}
						className="text-[12px]"
					>
						{testing ? "Testing…" : "Test Connection"}
					</Button>
					<Button
						variant="outline"
						size="sm"
						onClick={() => void onProbe()}
						disabled={testing || probing || busy}
						className="text-[12px]"
					>
						{probing ? "Probing…" : "Test Agent Path"}
					</Button>
					<Button
						size="sm"
						onClick={() => void onSave()}
						disabled={busy}
						className="bg-[#B9A3FF] text-[#14121F] text-[12px] hover:bg-[#C5AEFF]"
					>
						Save
					</Button>
				</DialogFooter>
			</DialogContent>
		</Dialog>
	);
}
