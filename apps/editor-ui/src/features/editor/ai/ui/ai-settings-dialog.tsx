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
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { gatewayDiscover, gatewayTest } from "../gateway/gateway-client";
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

	const [providerId, setProviderId] = useState<AIProviderId>("opencode");
	const [baseUrl, setBaseUrl] = useState("");
	const [apiKey, setApiKey] = useState("");
	const [remember, setRemember] = useState(false);
	const [changingKey, setChangingKey] = useState(false);
	const [model, setModel] = useState("");
	const [modelOptions, setModelOptions] = useState<string[]>([]);
	const [testing, setTesting] = useState(false);
	const [discovering, setDiscovering] = useState(false);
	const [showAdvanced, setShowAdvanced] = useState(false);

	const preset = PROVIDER_PRESETS[providerId];
	const isCustom = providerId === "custom";
	const vaultConnected = Boolean(gateway?.connected);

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
		setShowAdvanced(id === "custom");
	};

	/** Ensure the vault holds a credential, submitting the typed key if present. */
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
		setApiKey("");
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
		} else {
			// No new key typed: keep the existing vault credential, just record
			// the (possibly changed) provider/model selection.
			useAIStore.getState().setConnection({
				id: providerId,
				label: preset.label,
				baseUrl,
				model,
				transport: preset.transport,
			});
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
										if (apiKey && baseUrl) void discoverModels();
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
							<Select value={model} onValueChange={setModel}>
								<SelectTrigger className="h-9 bg-[#18181F] text-[13px]">
									<SelectValue />
								</SelectTrigger>
								<SelectContent>
									{modelOptions.map((m) => (
										<SelectItem key={m} value={m} className="text-[13px]">
											{m}
										</SelectItem>
									))}
								</SelectContent>
							</Select>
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
				</div>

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
						disabled={testing || busy}
						className="text-[12px]"
					>
						{testing ? "Testing…" : "Test Connection"}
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
