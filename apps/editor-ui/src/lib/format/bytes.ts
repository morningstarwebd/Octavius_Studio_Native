/**
 * Shared byte-size formatting.
 *
 * Two distinct unit systems are intentional: SI (1000-based) for figures
 * compared with driver output, binary (1024-based) for file sizes.
 */

function trimTrailingZero(value: number): string {
  const text = value.toFixed(1);
  return text.endsWith(".0") ? text.slice(0, -2) : text;
}

/** SI units — "512 B", "3.6 kB", "1.2 MB". */
export function formatBytesSI(bytes: number): string {
  const safe = Number.isFinite(bytes) ? bytes : 0;
  const abs = Math.abs(safe);
  if (abs < 1000) return `${Math.round(safe)} B`;
  if (abs < 1_000_000) return `${trimTrailingZero(safe / 1000)} kB`;
  return `${trimTrailingZero(safe / 1_000_000)} MB`;
}

/** Binary units — "512B", "1.5KB", "2.3MB". */
export function formatBytesBinary(bytes: number): string {
  if (bytes < 1024) return `${bytes}B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)}KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)}MB`;
}
