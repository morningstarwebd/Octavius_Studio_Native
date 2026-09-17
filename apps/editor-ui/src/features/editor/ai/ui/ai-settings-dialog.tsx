"use client";

import { useEffect, useState } from "react";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
  DialogFooter,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { toast } from "sonner";
import { useAIStore } from "../store/ai-store";
import {
  PROVIDER_LIST,
  PROVIDER_PRESETS,
  type AIProviderId,
} from "../types";
import { listModels, testConnection } from "../provider-registry";

interface AISettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function AISettingsDialog({ open, onOpenChange }: AISettingsDialogProps) {
  const connection = useAIStore((s) => s.connection);
  const setConnection = useAIStore((s) => s.setConnection);
  const clearConnection = useAIStore((s) => s.clearConnection);

  const [providerId, setProviderId] = useState<AIProviderId>("opencode");
  const [baseUrl, setBaseUrl] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [model, setModel] = useState("");
  const [modelOptions, setModelOptions] = useState<string[]>([]);
  const [testing, setTesting] = useState(false);
  const [discovering, setDiscovering] = useState(false);
  const [showAdvanced, setShowAdvanced] = useState(false);

  const preset = PROVIDER_PRESETS[providerId];
  const isCustom = providerId === "custom";

  // Sync local form from the stored connection when the dialog opens.
  useEffect(() => {
    if (!open) return;
    const cfg = connection;
    const id = (cfg?.id ?? "opencode") as AIProviderId;
    setProviderId(id);
    const p = PROVIDER_PRESETS[id];
    setBaseUrl(cfg?.baseUrl ?? p.defaultBaseUrl);
    setApiKey(cfg?.apiKey ?? "");
    setModel(cfg?.model ?? p.defaultModel ?? "");
    setModelOptions([]);
    setShowAdvanced(id === "custom");
    // Auto-populate the model list for saved connections so the user can switch
    // models immediately (e.g. away from a rate-limited free model) instead of
    // having to discover manually.
    if (cfg?.apiKey && p.supportsModelDiscovery) {
      void discoverModels({
        keyOverride: cfg.apiKey,
        baseOverride: cfg.baseUrl ?? p.defaultBaseUrl,
      });
    }
  }, [open, connection]);

  const onProviderChange = (id: AIProviderId) => {
    setProviderId(id);
    const p = PROVIDER_PRESETS[id];
    setBaseUrl(p.defaultBaseUrl);
    setModel(p.defaultModel ?? "");
    setModelOptions([]);
    setShowAdvanced(id === "custom");
  };

  async function discoverModels(opts?: {
    keyOverride?: string;
    baseOverride?: string;
  }) {
    const key = opts?.keyOverride ?? apiKey;
    const base = opts?.baseOverride ?? baseUrl;
    if (!base) return;
    setDiscovering(true);
    try {
      const res = await listModels({
        id: providerId,
        label: preset.label,
        baseUrl: base,
        apiKey: key,
        model: "",
      });
      if (res.error) {
        toast.error(`Model discovery failed: ${res.error}`);
        return;
      }

      // Show ALL models returned by the provider; allowlist only controls ordering.
      // New free models appear automatically without a code change.
      const allow = preset.supportedModels;
      let models: string[];
      if (allow && res.models.length) {
        const allowSet = new Set(allow);
        const inAllow = res.models.filter((id) => allowSet.has(id));
        const notInAllow = res.models.filter((id) => !allowSet.has(id));
        // Keep allowlisted order first, then alphabetical for new/discovered models
        const orderedAllow = allow.filter((id) => inAllow.includes(id));
        models = [...orderedAllow, ...notInAllow.sort()];
        if (notInAllow.length) {
          toast.info(`Found ${notInAllow.length} new model(s) not yet in the curated list — they are shown after the allowlisted ones.`);
        }
      } else {
        models = [...res.models].sort();
      }

      setModelOptions(models);
      if (models.length) {
        // saved/current model -> preset default (if supported) -> first supported.
        if (!models.includes(model)) {
          const fallback =
            preset.defaultModel && models.includes(preset.defaultModel)
              ? preset.defaultModel
              : models[0];
          setModel(fallback);
        }
        if (models.length > 1) toast.success(`Found ${models.length} supported models.`);
      } else {
        toast.info("No models listed — enter the model name manually.");
      }
    } finally {
      setDiscovering(false);
    }
  }

  // Cursor-style: the moment a key is entered, fetch the model list.
  const onApiKeyBlur = () => {
    if (apiKey && baseUrl) void discoverModels();
  };

  const onTest = async () => {
    setTesting(true);
    try {
      const res = await testConnection({
        id: providerId,
        label: preset.label,
        baseUrl,
        apiKey,
        model,
      });
      if (res.rateLimited) {
        toast.warning(
          res.warning ??
            "Connected, but this model is currently rate-limited. Try another model or wait before retrying.",
        );
      } else if (res.ok && res.warning) {
        toast.warning(res.warning);
      } else if (res.ok) {
        toast.success("Connected — the model is responding.");
      } else {
        toast.error(res.error ?? "Connection failed.");
      }
    } catch (e) {
      toast.error(e instanceof Error ? e.message : "Connection failed.");
    } finally {
      setTesting(false);
    }
  };

  const onSave = () => {
    if (!baseUrl) {
      toast.error("Base URL is required.");
      return;
    }
    if (preset.requiresApiKey && !apiKey) {
      toast.error(`An API key is required for ${preset.label}.`);
      return;
    }
    if (!model) {
      toast.error("A model name is required.");
      return;
    }
    setConnection({
      id: providerId,
      label: preset.label,
      baseUrl,
      apiKey,
      model,
      transport: preset.transport,
    });
    toast.success("Provider saved (kept in memory for this session).");
    onOpenChange(false);
  };

  const onClear = () => {
    clearConnection();
    setApiKey("");
    toast.info("Provider cleared from memory.");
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
            Your API key stays in browser memory only — sent only to your provider.
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="space-y-1.5">
            <Label className="text-[11px] font-medium text-[#9A9AA3]">Provider</Label>
            <Select value={providerId} onValueChange={(v) => onProviderChange(v as AIProviderId)}>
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
              <p className="text-[11px] leading-relaxed text-[#6F6F78]">{preset.hint}</p>
            )}
            {preset.supportedModels && (
              <p className="text-[11px] leading-relaxed text-[#6F6F78]">
                Model list is filtered to {preset.supportedModels.length} models this app can
                actually use.
              </p>
            )}
          </div>

          <div className="space-y-1.5">
            <Label className="text-[11px] font-medium text-[#9A9AA3]">
              API Key{preset.requiresApiKey && <span className="text-[#ff8a80]"> *</span>}
            </Label>
            <div className="flex items-center gap-2">
              <Input
                type="password"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                onBlur={onApiKeyBlur}
                placeholder={preset.requiresApiKey ? "Required — paste your key" : "Optional"}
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
          </div>

          <div className="space-y-1.5">
            <Label className="text-[11px] font-medium text-[#9A9AA3]">Model</Label>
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
              <Label className="text-[11px] font-medium text-[#9A9AA3]">Base URL</Label>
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
          <Button variant="ghost" size="sm" onClick={onClear} className="text-[12px]">
            Clear
          </Button>
          <Button variant="outline" size="sm" onClick={onTest} disabled={testing} className="text-[12px]">
            {testing ? "Testing…" : "Test Connection"}
          </Button>
          <Button
            size="sm"
            onClick={onSave}
            className="bg-[#B9A3FF] text-[#14121F] text-[12px] hover:bg-[#C5AEFF]"
          >
            Save
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
