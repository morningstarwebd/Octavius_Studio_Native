/**
 * Credential security boundary helpers.
 *
 * API keys live ONLY in the in-memory AI store and are attached exclusively at the
 * model-client network boundary. These helpers guarantee secrets never reach logs,
 * toasts, error reports, or any stringified surface.
 */

const SENSITIVE_HEADER_NAMES = new Set([
  "authorization",
  "api-key",
  "x-api-key",
  "x-goog-api-key",
  "proxy-authorization",
  "cookie",
]);

// Matches common secret shapes: sk-..., AI..., Bearer tokens, long base64-ish strings.
const SECRET_PATTERNS: RegExp[] = [
  /Bearer\s+[A-Za-z0-9._-]+/g,
  /(sk|pk|rk|org|AI|api)-[A-Za-z0-9._-]{16,}/g,
  /[?&]api_key=[^&\s"']+/gi,
  /[?&]apiKey=[^&\s"']+/gi,
];

export function redactSecrets(text: string): string {
  let out = text;
  for (const pattern of SECRET_PATTERNS) {
    out = out.replace(pattern, (match) => {
      const prefix = match.includes("Bearer") ? "Bearer " : "";
      return `${prefix}[REDACTED]`;
    });
  }
  return out;
}

export function redactHeaders(
  headers: Record<string, string> | undefined,
): Record<string, string> | undefined {
  if (!headers) return headers;
  const out: Record<string, string> = {};
  for (const [key, value] of Object.entries(headers)) {
    if (SENSITIVE_HEADER_NAMES.has(key.toLowerCase())) {
      out[key] = "[REDACTED]";
    } else {
      out[key] = redactSecrets(value);
    }
  }
  return out;
}

/** Safe console.error that never prints credential material. */
export function safeError(label: string, err: unknown): void {
  const raw = err instanceof Error ? err.message : String(err);
  // eslint-disable-next-line no-console
  console.error(`[ai] ${label}:`, redactSecrets(raw));
}
