/**
 * Volume for listening to the ORIGINAL while level-matched to the processed
 * loudness. To match original (before) to processed (after):
 *   V = 10^((LUFS_after - LUFS_before)/20), clamped to [0.05, 1].
 * Example: before=-12, after=-14 -> 10^(-2/20)=0.794 (attenuate louder orig).
 * Browser volume cannot exceed 1, so a quieter original cannot be amplified
 * to match — that direction clamps to 1.0 (documented limitation).
 */
export function levelMatchGain(lufsBefore: number, lufsAfter: number, match: boolean): number {
  if (!match || !Number.isFinite(lufsBefore) || !Number.isFinite(lufsAfter)) return 1;
  const g = Math.pow(10, (lufsAfter - lufsBefore) / 20);
  return Math.max(0.05, Math.min(1, g));
}
