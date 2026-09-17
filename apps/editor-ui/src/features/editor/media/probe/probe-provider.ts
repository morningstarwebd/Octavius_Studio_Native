/**
 * media/probe/probe-provider.ts
 *
 * The probe-provider seam. Every backend (browser, MediaInfo, future native
 * runtime) implements this interface and returns the canonical
 * MediaProbeResult. Consumers depend on the interface — never on a specific
 * provider — so providers are replaceable.
 */

import type { MediaProbeResult } from "../types";

export interface MediaProbeProvider {
  readonly name: string;
  /** Lower priority value runs earlier. */
  readonly priority: number;
  /** Whether this provider can attempt the file at all. */
  supports(file: File): boolean;
  /**
   * Probe the file. Should return a MediaProbeResult (never throw) carrying
   * diagnostics on failure so the manager can fall back to other providers.
   */
  probe(file: File): Promise<MediaProbeResult>;
}
