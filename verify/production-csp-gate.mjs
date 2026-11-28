#!/usr/bin/env node
/**
 * production-csp-gate.mjs — P0-8 config contract.
 *
 * The packaged build uses `tauri.prod.conf.json` as an override:
 *   pnpm --dir apps/desktop tauri build --config src-tauri/tauri.prod.conf.json
 *
 * This gate verifies the production policy is actually strict:
 *   - no `unsafe-eval`, no inline script execution
 *   - no dev localhost / ws:// origin in production
 *   - no wildcard `https:` connect destination (only known API hosts)
 *   - no remote frame sources
 *   - legitimate local media/IPC/preview sources are preserved
 *   - asset protocol scope is unchanged from the base config
 *
 * It does NOT claim to have exercised the packaged WebView. That check is a
 * separate, documented release-smoke step.
 */

import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(process.env.OCTAVIUS_ROOT ?? join(HERE, '..'));
const basePath = join(ROOT, 'apps/desktop/src-tauri/tauri.conf.json');
const prodPath = process.env.OCTAVIUS_PROD_CSP_CONFIG ?? join(ROOT, 'apps/desktop/src-tauri/tauri.prod.conf.json');

function directive(csp, name) {
  const found = csp
    .split(';')
    .map((part) => part.trim())
    .find((part) => part.startsWith(`${name} `));
  return found ? found.slice(name.length).trim() : '';
}

function run() {
  const failures = [];
  let prod;
  try {
    prod = JSON.parse(readFileSync(prodPath, 'utf8'));
  } catch (e) {
    return { ok: false, failures: [`cannot read prod CSP config: ${e}`], csp: '' };
  }
  const csp = prod?.app?.security?.csp ?? '';
  if (!csp) failures.push('prod config has no app.security.csp');

  const script = directive(csp, 'script-src');
  const connect = directive(csp, 'connect-src');
  const frame = directive(csp, 'frame-src');

  if (/unsafe-eval/.test(csp)) failures.push('unsafe-eval must not be allowed in production');
  if (/(^|\s)'unsafe-inline'/.test(script)) failures.push('script-src must not allow unsafe-inline');
  if (!script.includes("'self'")) failures.push("script-src must allow 'self'");
  // ipc.localhost and asset.localhost are REQUIRED Tauri origins; only the dev
  // server origin and raw WebSocket endpoints are forbidden in production.
  if (/localhost:3000|127\.0\.0\.1|ws:\/\/|wss:\/\//.test(connect)) {
    failures.push('production connect-src must not contain dev localhost or WebSocket origins');
  }
  if (/(^|\s)https:(\s|$)/.test(connect)) {
    failures.push('production connect-src must not use a wildcard https: destination');
  }
  if (!/https:\/\/api\.pexels\.com/.test(connect)) {
    failures.push('connect-src must preserve the Pexels media-search API used by the editor');
  }
  if (!connect.includes('ipc:') || !connect.includes('http://ipc.localhost')) {
    failures.push('connect-src must preserve native IPC');
  }
  if (!connect.includes('asset:') || !connect.includes('http://asset.localhost')) {
    failures.push('connect-src must preserve the asset protocol');
  }
  if (frame !== "'self'") failures.push(`frame-src must be 'self' only, got '${frame}'`);
  if (!/object-src 'none'/.test(csp)) failures.push("object-src 'none' is required");
  if (!/frame-ancestors 'none'/.test(csp)) failures.push("frame-ancestors 'none' is required");

  // Preserve local media: the base asset scope must be unchanged (the prod
  // override is CSP-only, so a scope edit would be an accidental regression).
  try {
    const base = JSON.parse(readFileSync(basePath, 'utf8'));
    const baseScope = JSON.stringify(base?.app?.security?.assetProtocol?.scope ?? []);
    const prodScope = JSON.stringify(prod?.app?.security?.assetProtocol?.scope ?? null);
    if (prodScope !== 'null' && prodScope !== baseScope) {
      failures.push('prod config must not override assetProtocol.scope');
    }
  } catch (e) {
    failures.push(`cannot read base config for scope comparison: ${e}`);
  }

  return { ok: failures.length === 0, failures, csp };
}

const result = run();
if (process.argv.includes('--json')) console.log(JSON.stringify(result, null, 2));
else {
  for (const f of result.failures) console.log(`FAIL ${f}`);
  console.log(result.ok ? 'PASS production CSP contract' : `FAIL (${result.failures.length})`);
}
process.exit(result.ok ? 0 : 1);
