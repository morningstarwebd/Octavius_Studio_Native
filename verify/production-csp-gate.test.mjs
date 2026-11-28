#!/usr/bin/env node
/** Positive/negative tests for production-csp-gate.mjs (P0-8). */

import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const GATE = resolve(dirname(fileURLToPath(import.meta.url)), 'production-csp-gate.mjs');
const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

let checks = 0;
function check(name, ok, detail = '') {
  checks += 1;
  if (!ok) {
    console.error(`FAIL ${name}${detail ? ` — ${detail}` : ''}`);
    process.exitCode = 1;
  } else console.log(`ok   ${name}`);
}

function run(configPath) {
  const r = spawnSync(process.execPath, [GATE, '--json'], {
    encoding: 'utf8',
    env: { ...process.env, OCTAVIUS_PROD_CSP_CONFIG: configPath },
  });
  try {
    return { status: r.status, json: JSON.parse(r.stdout) };
  } catch {
    return { status: r.status, json: null };
  }
}

function fixture(csp) {
  const dir = mkdtempSync(join(tmpdir(), 'octavius-prod-csp-'));
  const file = join(dir, 'prod.json');
  writeFileSync(file, JSON.stringify({ app: { security: { csp } } }), 'utf8');
  return { dir, file };
}

// NEGATIVE: unsafe-eval must redden the gate.
let f = fixture(
  "default-src 'self'; script-src 'self' 'unsafe-eval'; connect-src 'self' ipc: http://ipc.localhost asset: http://asset.localhost https://api.pexels.com; frame-src 'self'; object-src 'none'; frame-ancestors 'none'",
);
let r = run(f.file);
check('unsafe-eval is rejected', r.status === 1 && r.json?.ok === false);
check('failure names unsafe-eval', JSON.stringify(r.json?.failures).includes('unsafe-eval'));
rmSync(f.dir, { recursive: true, force: true });

// NEGATIVE: a dev localhost connect destination must redden the gate.
f = fixture(
  "default-src 'self'; script-src 'self'; connect-src 'self' http://localhost:3000 ws://localhost:3000 ipc: http://ipc.localhost asset: http://asset.localhost; frame-src 'self'; object-src 'none'; frame-ancestors 'none'",
);
r = run(f.file);
check('dev localhost is rejected', r.status === 1 && r.json?.ok === false);
rmSync(f.dir, { recursive: true, force: true });

// NEGATIVE: remote frames must redden the gate.
f = fixture(
  "default-src 'self'; script-src 'self'; connect-src 'self' ipc: http://ipc.localhost asset: http://asset.localhost https://api.pexels.com; frame-src https:; object-src 'none'; frame-ancestors 'none'",
);
r = run(f.file);
check('remote frame-src is rejected', r.status === 1 && r.json?.ok === false);
rmSync(f.dir, { recursive: true, force: true });

// POSITIVE: the real production config passes.
r = run(join(ROOT, 'apps/desktop/src-tauri/tauri.prod.conf.json'));
check('real production config passes', r.status === 0 && r.json?.ok === true, JSON.stringify(r.json?.failures));

console.log(`checks=${checks} exit=${process.exitCode ?? 0}`);
