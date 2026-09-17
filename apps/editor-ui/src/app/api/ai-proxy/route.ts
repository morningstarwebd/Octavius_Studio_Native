/**
 * Next.js API route: /api/ai-proxy
 *
 * Thin, stateless CORS relay for providers that are PROBE-CONFIRMED to block
 * direct browser calls (currently only OpenCode Zen: its preflight returns 404
 * with no Access-Control-Allow-Origin headers).
 *
 * Contract (deliberately dumb):
 *   request in -> forward verbatim -> stream response out.
 *
 * It MUST NOT: store or log credentials/bodies, persist conversations,
 * route models, own provider credentials, or contain any AI logic.
 * The user's API key arrives per request in the Authorization header and is
 * forwarded verbatim — never read, stored, or logged here.
 *
 * The allowlist is extended ONLY after an actual CORS probe proves the
 * provider blocks browser access. OpenAI and OpenRouter are verified
 * browser-direct and must stay direct.
 */
export const runtime = "nodejs";
export const dynamic = "force-dynamic";

const ALLOWED_TARGET_HOSTS = new Set<string>([
  "opencode.ai",
]);

/**
 * Strict method+path gating. The relay is ONLY permitted to:
 *  - GET  /zen/v1/models            (model discovery)
 *  - POST /zen/v1/chat/completions  (inference)
 * Anything else (e.g. /zen/v1/responses, /zen/v1/messages, arbitrary paths)
 * is rejected so this CORS relay can never become a general-purpose proxy.
 */
const ALLOWED_TARGET_PATHS: Record<string, string> = {
  GET: "/zen/v1/models",
  POST: "/zen/v1/chat/completions",
};

/** Abort the upstream fetch after this long so a hung provider can't pin a request. */
const REQUEST_TIMEOUT_MS = 30_000;

/** Reject unbounded bodies (streaming chat requests are small). */
const MAX_BODY_BYTES = 8 * 1024 * 1024;

/** Headers we forward from the browser to the provider. Minimal by design. */
const FORWARDABLE_REQUEST_HEADERS = new Set([
  "authorization",
  "content-type",
  "accept",
  "user-agent",
]);

/** Response headers we pass back to the browser. */
const FORWARDABLE_RESPONSE_HEADERS = [
  "content-type",
  "request-id",
  // Rate-limit signals so the SDK backoff can honor retry-after and the UI
  // can surface reset info.
  "retry-after",
  "x-ratelimit-limit",
  "x-ratelimit-remaining",
  "x-ratelimit-reset",
];

function isAllowedTarget(target: string): URL | null {
  try {
    const url = new URL(target);
    if (url.protocol !== "https:") return null;
    if (!ALLOWED_TARGET_HOSTS.has(url.hostname)) return null;
    return url;
  } catch {
    return null;
  }
}

async function handle(request: Request): Promise<Response> {
  const requestUrl = new URL(request.url);
  const targetParam = requestUrl.searchParams.get("target");

  if (!targetParam) {
    return Response.json({ error: "Missing target parameter." }, { status: 400 });
  }
  const target = isAllowedTarget(targetParam);
  if (!target) {
    return Response.json(
      { error: "Target host is not allowed for relay." },
      { status: 400 },
    );
  }

  // Strict method + exact path gating (prevents the relay from being leveraged
  // as a general proxy to other Zen endpoints or protocols).
  const allowedPath = ALLOWED_TARGET_PATHS[request.method];
  if (!allowedPath) {
    return Response.json(
      { error: "Method not supported by the relay." },
      { status: 405 },
    );
  }
  if (target.pathname !== allowedPath) {
    return Response.json(
      { error: "Target path is not allowed for relay." },
      { status: 400 },
    );
  }

  const headers: Record<string, string> = {};
  request.headers.forEach((value, key) => {
    if (FORWARDABLE_REQUEST_HEADERS.has(key.toLowerCase()) && value) {
      headers[key] = value;
    }
  });

  let body: string | undefined;
  if (request.method === "POST") {
    body = await request.text();
    if (body.length > MAX_BODY_BYTES) {
      return Response.json({ error: "Request body too large." }, { status: 413 });
    }
  }

  // Hard timeout applies ONLY until headers arrive — streaming chat can
  // legitimately run >30s for long answers / post-search generations.
  // After the initial fetch resolves, the body streams bound only to the
  // client's own abort signal (user cancel).
  const timeoutCtrl = new AbortController();
  const timeoutId = setTimeout(() => timeoutCtrl.abort(), REQUEST_TIMEOUT_MS);

  const combinedSignal = (() => {
    if (!request.signal || request.signal.aborted) return timeoutCtrl.signal;
    const ctrl = new AbortController();
    const onAbort = () => ctrl.abort((request.signal as any).reason ?? timeoutCtrl.signal.reason);
    request.signal.addEventListener("abort", onAbort, { once: true });
    timeoutCtrl.signal.addEventListener("abort", onAbort, { once: true });
    return ctrl.signal;
  })();

  let upstream: Response;
  try {
    upstream = await fetch(target.toString(), {
      method: request.method,
      headers,
      body,
      signal: combinedSignal,
      redirect: "error",
      cache: "no-store",
    });
  } catch {
    return Response.json(
      { error: "Relay could not reach the provider." },
      { status: 502 },
    );
  } finally {
    clearTimeout(timeoutId);
  }

  const responseHeaders = new Headers();
  responseHeaders.set("cache-control", "no-store");
  for (const name of FORWARDABLE_RESPONSE_HEADERS) {
    const value = upstream.headers.get(name);
    if (value) responseHeaders.set(name, value);
  }

  return new Response(upstream.body, {
    status: upstream.status,
    statusText: upstream.statusText,
    headers: responseHeaders,
  });
}

export async function GET(request: Request) {
  return handle(request);
}

export async function POST(request: Request) {
  return handle(request);
}
