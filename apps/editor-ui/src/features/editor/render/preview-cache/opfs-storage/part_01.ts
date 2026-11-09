// Part 1 of the split module (mechanical; logic unchanged).
export const OPFS_ROOT_NAME = "acs-preview-cache";
export const RENDER_DIR = "render-files";
export const PROXY_DIR = "proxies";
export const AUDIO_DIR = "audio";
export interface OPFSStorageHandle {
  /** Directory handle for render files */
  renderDir: FileSystemDirectoryHandle;
  /** Directory handle for proxy media */
  proxyDir: FileSystemDirectoryHandle;
  /** Directory handle for conformed audio */
  audioDir: FileSystemDirectoryHandle;
}
export type MemoryPressureConfig = {
  /** Warning threshold in bytes (default: 500MB) */
  warningBytes: number;
  /** Critical threshold in bytes (default: 1GB) */
  criticalBytes: number;
  /** Auto-prune when exceeding critical threshold */
  autoPrune: boolean;
  /** Maximum bytes to keep after pruning (default: 400MB) */
  pruneToBytes: number;
}
export interface MemoryPressureState {
  /** Current total usage in bytes */
  currentBytes: number;
  /** Warning threshold */
  warningBytes: number;
  /** Critical threshold */
  criticalBytes: number;
  /** Pressure level: "normal" | "warning" | "critical" */
  level: "normal" | "warning" | "critical";
  /** Whether auto-prune is active */
  autoPruning: boolean;
}
export const DEFAULT_PRESSURE_CONFIG: MemoryPressureConfig = {
  warningBytes: 500 * 1024 * 1024,   // 500 MB
  criticalBytes: 1024 * 1024 * 1024,  // 1 GB
  autoPrune: true,
  pruneToBytes: 400 * 1024 * 1024,    // 400 MB
};
