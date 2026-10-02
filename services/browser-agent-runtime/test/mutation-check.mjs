// Mutation check for the characterisation tests.
//
// A characterisation test that cannot fail is worse than no test: it reads as
// coverage while proving nothing. This script deliberately breaks `observe.mjs`
// six ways — each one a real defect class this codebase has (D3, D5, D12, §102)
// — and asserts the suite catches every one.
//
// Run: node test/mutation-check.mjs   (not part of `pnpm test`; it edits source)

import { readFileSync, writeFileSync, rmSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const SRC = fileURLToPath(new URL("../src/observe.mjs", import.meta.url));
const ORIGINAL = readFileSync(SRC, "utf8");

// A REAL backup on disk, written before any mutation. An earlier version kept
// the pristine copy only in memory, so an interrupted run left the source
// permanently mutated. Restore from this file, never from an in-memory copy.
const BACKUP_FILE = `${SRC}.orig`;
writeFileSync(BACKUP_FILE, ORIGINAL, "utf8");

const MUTATIONS = [
  {
    name: "sanitizeElementId lets quotes through (injection guard removed)",
    find: 'return String(id ?? "").replace(/[^a-zA-Z0-9_-]/g, "");',
    replace: 'return String(id ?? "");',
  },
  {
    name: "buildObservation diffs by array position (the D3 storm)",
    find: "const prevIds = new Set(prevElements.map((e) => e.id));",
    replace: "const prevIds = new Set(prevElements.map((_e, i) => String(i)));",
  },
  {
    name: "buildObservation drops `removed` (D5 half of the dropped-fields bug)",
    find: "const removed = prevElements.filter((e) => !nextIds.has(e.id)).map((e) => e.id);",
    replace: "const removed = [];",
  },
  {
    name: "buildObservation stops stamping trust (D5)",
    find: "trust: TRUST_TAG,",
    replace: "",
  },
  {
    name: "detectAuthState can no longer return `required` (D12)",
    find: 'if (hasPasswordField) return "required";',
    replace: 'return "unknown";',
  },
  {
    name: "SCRAPER_SOURCE leaks credential values (§102)",
    find: "value: credential ? undefined",
    replace: 'value: String(node.value ?? "")',
  },
  {
    name: "SCRAPER_SOURCE stops selecting inputs (silent coverage loss)",
    find: "'a,button,input,textarea,select,",
    replace: "'a,button,",
  },
  {
    name: "MAX_ELEMENTS budget silently raised 160 -> 1600 (§159)",
    find: "export const MAX_ELEMENTS = 160;",
    replace: "export const MAX_ELEMENTS = 1600;",
  },
];

/** @returns {{pass: number, fail: number}} */
function runSuite() {
  try {
    const out = execFileSync(process.execPath, ["--test", "test/**/*.test.mjs"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
    return { pass: num(out, /# pass (\d+)|ℹ pass (\d+)/), fail: num(out, /# fail (\d+)|ℹ fail (\d+)/) };
  } catch (error) {
    const stdout = error instanceof Error && "stdout" in error ? String(error.stdout ?? "") : "";
    const stderr = error instanceof Error && "stderr" in error ? String(error.stderr ?? "") : "";
    const out = `${stdout}${stderr}`;
    return { pass: num(out, /# pass (\d+)|ℹ pass (\d+)/), fail: num(out, /# fail (\d+)|ℹ fail (\d+)/) };
  }
}

/**
 * @param {string} text
 * @param {RegExp} re
 */
function num(text, re) {
  const m = re.exec(text);
  if (!m) return -1;
  return Number(m[1] ?? m[2]);
}

let escaped = 0;
try {
  const baseline = runSuite();
  console.log(`baseline: pass=${baseline.pass} fail=${baseline.fail}`);
  if (baseline.fail !== 0) {
    console.error("baseline is not green — fix that before trusting this check");
    process.exit(1);
  }

  for (const mutation of MUTATIONS) {
    if (!ORIGINAL.includes(mutation.find)) {
      console.log(`SKIP  (anchor not found)  ${mutation.name}`);
      escaped += 1;
      continue;
    }
    writeFileSync(SRC, ORIGINAL.replace(mutation.find, mutation.replace), "utf8");
    const result = runSuite();
    writeFileSync(SRC, readFileSync(BACKUP_FILE, "utf8"), "utf8");
    if (result.fail > 0) {
      console.log(`CAUGHT  (${result.fail} failing)  ${mutation.name}`);
    } else {
      console.log(`ESCAPED  !!!  ${mutation.name}`);
      escaped += 1;
    }
  }
} finally {
  // Restore from the on-disk backup, not the in-memory ORIGINAL.
  writeFileSync(SRC, readFileSync(BACKUP_FILE, "utf8"), "utf8");
  rmSync(BACKUP_FILE, { force: true });
}

console.log(
  escaped === 0
    ? `\nall ${MUTATIONS.length} mutations caught — the suite has teeth`
    : `\n${escaped} mutation(s) escaped — the suite is weaker than it looks`,
);
process.exit(escaped === 0 ? 0 : 1);
