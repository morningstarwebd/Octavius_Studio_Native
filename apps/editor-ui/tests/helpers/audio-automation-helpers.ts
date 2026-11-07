/**
 * Test helper mirroring the automation value transform (Rust rack binds the
 * same UI-domain → DSP-domain mapping). Kept separate so tests exercise the
 * math without importing any scheduling code.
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
