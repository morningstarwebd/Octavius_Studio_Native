import type { TransitionFamily } from "./family-map";

export interface TransitionFrameDiagnostic {
  frame: number;
  kind: string;
  family: TransitionFamily;
  renderer: string;
  progress: number;
  durationMs: number;
  direction: string;
  width: number;
  height: number;
  parameterValues: Record<string, number>;
}

let enabled = true;

export function setTransitionDiagnosticsEnabled(value: boolean): void {
  enabled = value;
}

const FIELD_ORDER: (keyof TransitionFrameDiagnostic)[] = [
  "frame",
  "kind",
  "family",
  "renderer",
  "progress",
  "durationMs",
  "direction",
  "width",
  "height",
  "parameterValues",
];

export function logTransitionFrame(d: TransitionFrameDiagnostic): void {
  if (!enabled) return;
  const parts = FIELD_ORDER.map((f) => {
    const v = d[f];
    if (f === "parameterValues") {
      return `params=${JSON.stringify(v)}`;
    }
    return `${f}=${v}`;
  });
  // eslint-disable-next-line no-console
  console.debug(`[transition] ${parts.join(" ")}`);
}

export function summarizeDiagnostics(
  entries: TransitionFrameDiagnostic[],
): string {
  if (entries.length === 0) return "no transition frames rendered";
  const first = entries[0];
  const last = entries[entries.length - 1];
  return (
    `transition ${first.kind} (${first.family}/${first.renderer}) ` +
    `${entries.length} frames, progress ${first.progress}..${last.progress}`
  );
}
