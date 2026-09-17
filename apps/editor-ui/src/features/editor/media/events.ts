/**
 * media/events.ts
 *
 * Typed import event bus. The import pipeline and background jobs emit events
 * here; the UI and integration layer subscribe instead of polling. Future
 * batch imports, background queues and progress indicators build on this.
 */

import type {
  MediaCapabilities,
  MediaProbeResult,
  DecodeStrategy,
  ImportDiagnostic,
  ImportStage,
  PersistStatus,
  ResolvedAssetStatus,
} from "./types";

export type ImportEventName =
  | "import:started"
  | "import:progress"
  | "import:probe-finished"
  | "import:metadata-ready"
  | "import:thumbnail-ready"
  | "import:persist-finished"
  | "import:completed"
  | "import:failed"
  | "import:resolved";

export interface ImportStartedEvent {
  fileId: string;
  fileName: string;
  fileSize: number;
}

export interface ImportProgressEvent {
  fileId: string;
  stage: ImportStage;
  percent: number;
}

export interface ImportProbeFinishedEvent {
  fileId: string;
  probe: MediaProbeResult;
}

export interface ImportMetadataReadyEvent {
  fileId: string;
  assetId: string;
  probe: MediaProbeResult;
  capabilities: MediaCapabilities;
  strategy: DecodeStrategy;
}

export interface ImportThumbnailReadyEvent {
  fileId: string;
  assetId: string;
  thumbnailUrl?: string;
}

export interface ImportPersistFinishedEvent {
  fileId: string;
  assetId: string;
  status: PersistStatus;
  assetRef?: string;
  error?: string;
}

export interface ImportCompletedEvent {
  fileId: string;
  assetId: string;
  runtimeUrl: string;
  diagnostics: readonly ImportDiagnostic[];
}

export interface ImportFailedEvent {
  fileId: string;
  fileName: string;
  diagnostics: readonly ImportDiagnostic[];
}

export interface ImportResolvedEvent {
  assetRef: string;
  status: ResolvedAssetStatus;
}

export interface ImportEventMap {
  "import:started": ImportStartedEvent;
  "import:progress": ImportProgressEvent;
  "import:probe-finished": ImportProbeFinishedEvent;
  "import:metadata-ready": ImportMetadataReadyEvent;
  "import:thumbnail-ready": ImportThumbnailReadyEvent;
  "import:persist-finished": ImportPersistFinishedEvent;
  "import:completed": ImportCompletedEvent;
  "import:failed": ImportFailedEvent;
  "import:resolved": ImportResolvedEvent;
}

export type ImportEventListener<K extends ImportEventName = ImportEventName> = (
  payload: ImportEventMap[K],
) => void;

export class ImportEventBus {
  private listeners = new Map<ImportEventName, Set<ImportEventListener>>();

  on<K extends ImportEventName>(name: K, listener: ImportEventListener<K>): () => void {
    let set = this.listeners.get(name);
    if (!set) {
      set = new Set();
      this.listeners.set(name, set);
    }
    set.add(listener as ImportEventListener);
    return () => this.off(name, listener);
  }

  off<K extends ImportEventName>(name: K, listener: ImportEventListener<K>): void {
    this.listeners.get(name)?.delete(listener as ImportEventListener);
  }

  emit<K extends ImportEventName>(name: K, payload: ImportEventMap[K]): void {
    const set = this.listeners.get(name);
    if (!set) return;
    for (const listener of set) {
      try {
        (listener as ImportEventListener<K>)(payload);
      } catch (error) {
        console.error(`[media-events] listener for ${name} failed`, error);
      }
    }
  }

  clear(): void {
    this.listeners.clear();
  }
}

/** Singleton event bus for all media imports. */
export const importEventBus = new ImportEventBus();
