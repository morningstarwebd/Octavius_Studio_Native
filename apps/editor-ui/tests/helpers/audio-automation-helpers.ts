/**
 * Test helper mirroring the scheduler's value transform (schedule-webaudio.ts).
 * Kept separate so tests exercise the same math without importing Web Audio
 * scheduling code.
 */
export function applyTransform(
  v: number,
  t: "none" | "db" | "negDb" | "pct" | "invPct" | "msSec"
): number {
  switch (t) {
    case "db": return Math.pow(10, v / 20);
    case "negDb": return Math.pow(10, -v / 20);
    case "pct": return v / 100;
    case "invPct": return 1 - v / 100;
    case "msSec": return v / 1000;
    default: return v;
  }
}
