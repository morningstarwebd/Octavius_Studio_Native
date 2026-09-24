import { createInterface } from "node:readline";
import { Makra } from "./vendor/src/index.js";

const client = new Makra({ timeout: 120000, maxRetries: 2 });

function respond(type, requestId, payload = {}) {
  process.stdout.write(`${JSON.stringify({ type, requestId, ...payload })}\n`);
}

function validateSchema(schema) {
  if (!schema || typeof schema !== "object" || Array.isArray(schema)) throw new Error("EXTRACTION_INVALID_SCHEMA");
  let fields = 0;
  let depth = 0;
  const visit = (value, currentDepth) => {
    if (fields > 32 || currentDepth > 4) throw new Error("EXTRACTION_SCHEMA_TOO_LARGE");
    if (!value || typeof value !== "object") return;
    for (const child of Object.values(value)) {
      fields += 1;
      if (typeof child === "string" && child.length > 500) throw new Error("EXTRACTION_SCHEMA_TOO_LARGE");
      if (Array.isArray(child)) {
        if (child.length > 20) throw new Error("EXTRACTION_SCHEMA_TOO_LARGE");
        for (const item of child) visit(item, currentDepth + 1);
      } else {
        visit(child, currentDepth + 1);
      }
    }
  };
  visit(schema, depth);
  return schema;
}

const input = createInterface({ input: process.stdin, crlfDelay: Infinity });
for await (const line of input) {
  if (!line.trim()) continue;
  let request;
  try { request = JSON.parse(line); } catch { continue; }
  if (request.type !== "extract") {
    respond("operation.error", request.requestId, { code: "ACTION_NOT_ALLOWED", message: "Unsupported Makra operation" });
    continue;
  }
  try {
    const url = new URL(request.url);
    if (url.protocol !== "https:") throw new Error("EXTRACTION_URL_BLOCKED");
    const schema = validateSchema(request.schema ?? { title: "string", description: "string" });
    const data = await client.extract({ urls: [url.toString()], schema, signal: request.signal ? AbortSignal.timeout(120000) : undefined });
    respond("operation.ok", request.requestId, { result: { data, trust: "untrusted-web-content" } });
  } catch (error) {
    respond("operation.error", request.requestId, { code: "EXTRACTION_UNAVAILABLE", message: error instanceof Error ? error.message : String(error) });
  }
}
