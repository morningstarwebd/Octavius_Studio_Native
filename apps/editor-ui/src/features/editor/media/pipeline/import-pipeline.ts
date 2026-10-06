/**
 * media/pipeline/import-pipeline.ts
 *
 * The import orchestrator: validate → detect → probe → capability → strategy
 * → normalize → register. The pipeline ENDS at registration — persistence and
 * thumbnail generation are fire-and-forget background jobs that never block
 * the caller. Every stage emits events on the import event bus and records
 * timing on the telemetry instance so integration layers can render progress
 * and diagnose slowness without coupling to pipeline internals.
 *
 * Providers (probe, registry, hasher, store) are injected through the
 * constructor; the default singleton wires the production implementations.
 */

import type {
  ImportDiagnostic,
  ImportLimits,
  ImportPlan,
  ImportResult,
  MediaCapabilities,
  MediaCodecId,
  MediaContainerId,
  PersistStatus,
} from "../types";
import { MEDIA_PROBE_RESULT_VERSION } from "../types";
import type { MediaKind } from "../kinds";
import { deriveKind } from "../kinds";
import { importEventBus } from "../events";
import { ImportTelemetry } from "../telemetry";
import { detectContainerFromFile, readFileHeader } from "../probe/browser-probe";
import type { ProbeManager } from "../probe/probe-manager";
import { probeManager } from "../probe/probe-manager";
import { CapabilityRegistry, type CapabilityRegistry as CapabilityRegistryType } from "../capabilities/capability-registry";
import { getBrowserDecodeMatrix } from "../capabilities/browser-decoding";
import { resolveImportPlan, type StrategyContext } from "../capabilities/strategy";
import { normalizeProbeResult } from "./normalize";
import { getHasher } from "../storage/hashing";
import { assetRefFileName, createAssetRef } from "../storage/asset-ref";
import { opfsMediaStore } from "../storage/opfs-media-store";
import { backgroundJobs, type BackgroundJobRunner } from "../storage/background-jobs";

export const DEFAULT_IMPORT_LIMITS: ImportLimits = {
  maxBytes: 8 * 1024 * 1024 * 1024, // 8 GB
  maxChunkBytes: 64 * 1024 * 1024,
};

export interface ImportFileInput {
  file: File;
  /** Stable caller-supplied id (e.g. an upload id). Defaults to a generated asset id. */
  fileId?: string;
  limits?: ImportLimits;
  strategyContext?: Partial<StrategyContext>;
  /** Only run fast (metadata) probes; skip the deep MediaInfo probe. */
  fastOnly?: boolean;
}

export interface ImportPipeline {
  importFile(input: ImportFileInput): Promise<ImportResult>;
}

function makeId(prefix: string): string {
  if (typeof globalThis.crypto !== "undefined" && "randomUUID" in globalThis.crypto) {
    return `${prefix}_${globalThis.crypto.randomUUID()}`;
  }
  return `${prefix}_${Date.now()}_${Math.random().toString(36).slice(2)}`;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

interface Validation {
  ok: boolean;
  diagnostics: ImportDiagnostic[];
}

function validateFile(file: File | undefined, limits: ImportLimits): Validation {
  if (!file || !file.name) {
    return { ok: false, diagnostics: [{ code: "NOT_MEDIA", severity: "error", message: "No file was provided." }] };
  }
  if (file.size === 0) {
    return { ok: false, diagnostics: [{ code: "EMPTY_FILE", severity: "error", message: "The file is empty." }] };
  }
  if (file.size > limits.maxBytes) {
    return {
      ok: false,
      diagnostics: [
        {
          code: "FILE_TOO_LARGE",
          severity: "error",
          message: `File is ${formatBytes(file.size)}; the import limit is ${formatBytes(limits.maxBytes)}.`,
        },
      ],
    };
  }
  return { ok: true, diagnostics: [] };
}

function mergeDiagnostics(...groups: readonly (readonly ImportDiagnostic[])[]): ImportDiagnostic[] {
  const seen = new Set<string>();
  const out: ImportDiagnostic[] = [];
  for (const group of groups) {
    for (const diagnostic of group) {
      const key = `${diagnostic.code}|${diagnostic.message}`;
      if (seen.has(key)) continue;
      seen.add(key);
      out.push(diagnostic);
    }
  }
  return out;
}

function rejectedResult(file: File, fileId: string, diagnostics: ImportDiagnostic[]): ImportResult {
  return {
    assetId: fileId,
    probe: {
      version: MEDIA_PROBE_RESULT_VERSION,
      source: "browser",
      container: "unknown",
      streams: [],
      durationMs: { value: 0, source: "browser", confidence: "unknown" },
      diagnostics: [],
    },
    plan: {
      action: "reject",
      strategy: "unsupported",
      capabilities: {
        browserDecodable: false,
        nativeDecodable: false,
        ffmpegDecodable: false,
        exportable: false,
        proxiable: false,
        scrubbable: false,
      },
      diagnostics,
    },
    runtimeUrl: "",
    kind: "video",
    fileName: file.name,
    fileSize: file.size,
    diagnostics,
  };
}

/** Background persistence runner: writes the original bytes into OPFS. */
const PERSIST_RUNNER: BackgroundJobRunner<{ fileId: string; file: File; assetRef: string }> = {
  run: async (payload, ctx) => {
    ctx.reportProgress(10);
    const fileName = assetRefFileName(payload.assetRef);
    if (!fileName) return { status: "failed" as PersistStatus };
    if (!(await opfsMediaStore.checkSupport())) return { status: "skipped" as PersistStatus };
    ctx.reportProgress(40);
    const ok = await opfsMediaStore.put(fileName, payload.file);
    ctx.reportProgress(100);
    return ok ? { status: "persisted" as PersistStatus } : { status: "failed" as PersistStatus };
  },
};

backgroundJobs.register("persist", PERSIST_RUNNER);

export interface ImportPipelineDeps {
  probe: ProbeManager;
  registry: CapabilityRegistryType;
  limits: ImportLimits;
}

export class ImportPipelineImpl implements ImportPipeline {
  constructor(private readonly deps: ImportPipelineDeps) {}

  async importFile(input: ImportFileInput): Promise<ImportResult> {
    const { file } = input;
    const fileId = input.fileId ?? makeId("asset");
    const limits = input.limits ?? this.deps.limits;
    const telemetry = new ImportTelemetry(fileId, file.name, file.size);

    const strategyContext: StrategyContext = {
      nativeRuntimeAvailable: input.strategyContext?.nativeRuntimeAvailable ?? false,
      ffmpegAvailable: input.strategyContext?.ffmpegAvailable ?? false,
      preference: input.strategyContext?.preference,
    };

    importEventBus.emit("import:started", { fileId, fileName: file.name, fileSize: file.size });

    telemetry.mark("validating");
    const validation = validateFile(file, limits);
    if (!validation.ok) {
      importEventBus.emit("import:failed", { fileId, fileName: file.name, diagnostics: validation.diagnostics });
      telemetry.mark("failed");
      telemetry.finish();
      return rejectedResult(file, fileId, validation.diagnostics);
    }
    importEventBus.emit("import:progress", { fileId, stage: "validating", percent: 10 });

    telemetry.mark("detecting");
    let detectedContainer: MediaContainerId = "unknown";
    let detectedKind: MediaKind = "video";
    try {
      const header = await readFileHeader(file);
      const detected = detectContainerFromFile(file, header);
      detectedContainer = detected.container;
      // The name's kind matters for the containers that hold both pictures and
      // samples: `.m4a` is an `mp4` container, and reading the container alone
      // routed it to a video track where it could never produce a sound.
      detectedKind = deriveKind({
        container: detected.container,
        hintedKind: detected.kind,
      });
    } catch {
      // Detection is a hint only; the probe still runs.
    }
    importEventBus.emit("import:progress", { fileId, stage: "detecting", percent: 20 });

    telemetry.mark("probing");
    importEventBus.emit("import:progress", { fileId, stage: "probing", percent: 30 });
    const probe = await this.deps.probe.probe(file, { fastOnly: input.fastOnly });
    telemetry.mark("metadata-ready");
    importEventBus.emit("import:probe-finished", { fileId, probe });
    importEventBus.emit("import:progress", { fileId, stage: "metadata-ready", percent: 55 });

    telemetry.mark("capability-check");
    const container: MediaContainerId = probe.container !== "unknown" ? probe.container : detectedContainer;
    const videoStream = probe.streams.find((s) => s.kind === "video");
    const videoCodec = videoStream?.codec as MediaCodecId | undefined;
    const audioCodecs = probe.streams
      .filter((s) => s.kind === "audio")
      .map((s) => s.codec as MediaCodecId);
    const capabilities: MediaCapabilities = this.deps.registry.get({
      container,
      kind: detectedKind,
      videoCodec,
      audioCodecs,
    });

    const plan: ImportPlan = resolveImportPlan(capabilities, strategyContext, {
      container,
      videoCodec,
    });

    importEventBus.emit("import:metadata-ready", {
      fileId,
      assetId: fileId,
      probe,
      capabilities,
      strategy: plan.strategy,
    });
    importEventBus.emit("import:progress", { fileId, stage: "capability-check", percent: 70 });

    telemetry.mark("normalizing");
    const normalized = normalizeProbeResult(probe);
    importEventBus.emit("import:progress", { fileId, stage: "normalizing", percent: 80 });

    telemetry.mark("registering");
    let assetRef: string | undefined;
    try {
      const hash = await getHasher("sha256").hash(file);
      assetRef = createAssetRef("sha256", hash);
    } catch {
      // Hashing unavailable (e.g. no WebCrypto) — identity falls back to runtime URL.
    }
    const runtimeUrl = URL.createObjectURL(file);
    const diagnostics = mergeDiagnostics(probe.diagnostics, plan.diagnostics, normalized.warnings);

    const result: ImportResult = {
      assetId: fileId,
      probe: normalized.probe,
      plan,
      assetRef,
      runtimeUrl,
      kind: normalized.kind,
      fileName: file.name,
      fileSize: file.size,
      diagnostics,
    };

    importEventBus.emit("import:progress", { fileId, stage: "registering", percent: 90 });
    importEventBus.emit("import:completed", { fileId, assetId: fileId, runtimeUrl, diagnostics });
    importEventBus.emit("import:progress", { fileId, stage: "completed", percent: 100 });
    telemetry.mark("completed");
    telemetry.finish();

    // Fire-and-forget persistence — registration never waits for the write.
    if (plan.action === "accept" && assetRef) {
      this.enqueuePersist(fileId, file, assetRef);
    }

    return result;
  }

  private enqueuePersist(fileId: string, file: File, assetRef: string): void {
    const jobId = backgroundJobs.submit("persist", { fileId, file, assetRef });
    const unsubscribe = backgroundJobs.subscribe((job) => {
      if (job.id !== jobId) return;
      unsubscribe();
      let status: PersistStatus = "pending";
      if (job.status === "completed") {
        status = (job.result as { status?: PersistStatus } | undefined)?.status ?? "persisted";
      } else if (job.status === "failed") {
        status = "failed";
      } else if (job.status === "cancelled") {
        status = "skipped";
      }
      importEventBus.emit("import:persist-finished", {
        fileId,
        assetId: fileId,
        status,
        assetRef,
        error: job.error,
      });
    });
  }
}

/** Production pipeline: browser + MediaInfo probes, runtime decode matrix. */
export const importPipeline: ImportPipeline = new ImportPipelineImpl({
  probe: probeManager,
  registry: CapabilityRegistry.withRuntimeMatrix(getBrowserDecodeMatrix()),
  limits: DEFAULT_IMPORT_LIMITS,
});
