#!/usr/bin/env node
/**
 * historical-instruction-guard.mjs — CI guard for P0-1.
 *
 * The retired audio-engine autonomous prompt used to sit at docs/AGENTS.md and
 * was surfaced to an agent as active session instructions ("never ask the
 * human", "commits are pre-authorized"). It is record-only history and now
 * lives under docs/ARCHIVE/. This gate fails if that directive language ever
 * reappears in an ACTIVE agent-instruction file.
 *
 * HISTORICAL MATERIAL IS NOT DELETED: files under docs/ARCHIVE/ are excluded.
 *
 * USAGE
 *   node verify/historical-instruction-guard.mjs
 *   node verify/historical-instruction-guard.mjs --json
 *   OCTAVIUS_ROOT=/tmp/fixture node verify/historical-instruction-guard.mjs
 */

import { readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(process.env.OCTAVIUS_ROOT ?? join(HERE, '..'));

const ACTIVE_NAMES = new Set(['AGENTS.md', 'CLAUDE.md', 'copilot-instructions.md']);
const EXCLUDED_DIRS = new Set(['node_modules', '.git', 'ARCHIVE', 'target', 'out', '.next']);

// Fragments that only ever meant "an autonomous agent must act now and commit".
// A pointer file may quote the file's history, but not these directives.
const DIRECTIVE_PATTERNS = [
  /You do not ask the human questions/i,
  /Proceeding is always correct/i,
  /asking is always wrong/i,
  /Git commits are pre-authorized/i,
  /execute the remaining plan end-to-end/i,
  /never block on a question/i,
  /do not wait for approval/i,
];

function* activeInstructionFiles(dir, depth = 0) {
  if (depth > 12) return;
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  for (const entry of entries) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!EXCLUDED_DIRS.has(entry.name) && !entry.name.startsWith('.')) {
        yield* activeInstructionFiles(full, depth + 1);
      }
    } else if (ACTIVE_NAMES.has(entry.name) && statSync(full).isFile()) {
      yield full;
    }
  }
}

function run() {
  const failures = [];
  const scanned = [];
  for (const file of activeInstructionFiles(ROOT)) {
    const rel = relative(ROOT, file).split(sep).join('/');
    scanned.push(rel);
    const text = readFileSync(file, 'utf8');
    for (const pattern of DIRECTIVE_PATTERNS) {
      if (pattern.test(text)) {
        failures.push(
          `${rel}: historical autonomous directive language (${pattern.source}) ` +
            'in an ACTIVE instruction file. Keep such material in docs/ARCHIVE/ only.',
        );
      }
    }
  }
  return { ok: failures.length === 0, failures, scanned };
}

const result = run();
if (process.argv.includes('--json')) {
  console.log(JSON.stringify(result, null, 2));
} else {
  console.log(`active instruction files scanned: ${result.scanned.length}`);
  for (const f of result.failures) console.log(`FAIL ${f}`);
  console.log(result.ok ? 'PASS historical instruction guard' : `FAIL (${result.failures.length})`);
}
process.exit(result.ok ? 0 : 1);
