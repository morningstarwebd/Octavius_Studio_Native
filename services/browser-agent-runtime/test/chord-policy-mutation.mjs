// Mutation check for `chord_policy.rs`.
//
// The keyboard fence is a security control. A test that only proves "every
// member of the list behaves as the list says" is tautological: delete an entry
// and it passes having verified less. The dangerous direction is a SHRUNK
// fence — `Ctrl+T` removed from the deny-list, `Space` removed from the allow
// list — and that is exactly what four mutations escaped on the first attempt.
//
// So the mutations below deliberately all shrink or invert the fence, and this
// script fails if any of them survives.
//
// Run: node test/chord-policy-mutation.mjs   (not part of `pnpm test`; it edits Rust)

import { readFileSync, writeFileSync, rmSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const SRC = fileURLToPath(
  new URL("../../../apps/desktop/src-tauri/src/browser/chord_policy.rs", import.meta.url),
);
const ORIGINAL = readFileSync(SRC, "utf8");

// A REAL backup on disk, written before any mutation. An earlier version kept
// the pristine copy only in memory, so an interrupted run left the source
// permanently mutated. Restore from this file, never from an in-memory copy.
const BACKUP_FILE = `${SRC}.orig`;
writeFileSync(BACKUP_FILE, ORIGINAL, "utf8");

/** The early-return deny block, as it appears in `evaluate()`. */
const DENY_BLOCK = `    if DENIED_BROWSER_CHROME.iter().any(|d| normalise(d) == key) {
        return Err(Denial::BrowserChrome);
    }
`;

/**
 * The whole decision cascade of `evaluate()`. Relocating the deny-list to the
 * BOTTOM of it is the precedence break — and unlike a naive deletion it still
 * compiles, so the suite has to catch it with an assertion rather than a build
 * error.
 */
const CASCADE = `${DENY_BLOCK}    if ALLOWED_SINGLE_KEYS.iter().any(|k| normalise(k) == key) {
        return Ok(());
    }
    if ALLOWED_CHORDS.iter().any(|k| normalise(k) == key) {
        return Ok(());
    }
    if is_function_key(&key) {
        return Ok(());
    }
    Err(Denial::NotAllowlisted)`;

const CASCADE_WITH_DENY_LAST = `    if ALLOWED_SINGLE_KEYS.iter().any(|k| normalise(k) == key) {
        return Ok(());
    }
    if ALLOWED_CHORDS.iter().any(|k| normalise(k) == key) {
        return Ok(());
    }
    if is_function_key(&key) {
        return Ok(());
    }
${DENY_BLOCK}    Err(Denial::NotAllowlisted)`;

const MUTATIONS = [
  {
    name: "deny-list loses precedence (checked last, still compiles)",
    find: CASCADE,
    replace: CASCADE_WITH_DENY_LAST,
  },
  { name: "Ctrl+T dropped from the deny-list (untracked new tab)", find: '    "Ctrl+T",     // new tab\n', replace: "" },
  { name: "Ctrl+L dropped from the deny-list (address-bar escape)", find: '    "Ctrl+L",     // focus the address bar (navigates outside the tool layer)\n', replace: "" },
  { name: "Ctrl+W dropped from the deny-list (close tab)", find: '    "Ctrl+W",     // close tab\n', replace: "" },
  { name: "F5 dropped from the deny-list (reload behind the tool layer)", find: '    "F5",         // reload', replace: '    // removed "F5",' },
  { name: "Space dropped from the allow-list", find: '    "Space",\n', replace: "" },
  { name: "Ctrl+V dropped from the allow-list (paste)", find: '    "Ctrl+V",\n', replace: "" },
  { name: "Ctrl+A dropped from the allow-list (select-all)", find: '    "Ctrl+A",\n', replace: "" },
  { name: "an extra chord smuggled in (Ctrl+Q)", find: '    "Ctrl+A",', replace: '    "Ctrl+Q",\n    "Ctrl+A",' },
  { name: "function keys stop being recognised", find: "fn is_function_key(key: &str) -> bool {", replace: "fn is_function_key(key: &str) -> bool {\n    if true { return false; }" },
  { name: "denial_reason returns None for a denied chord", find: "    evaluate(spec).err().map(|denial| denial.message(spec))", replace: "    let _ = spec;\n    None" },
  { name: "is_allowed ignores the deny-list entirely", find: "pub fn is_allowed(spec: &str) -> bool {\n    evaluate(spec).is_ok()\n}", replace: "pub fn is_allowed(spec: &str) -> bool {\n    ALLOWED_SINGLE_KEYS.contains(&spec) || ALLOWED_CHORDS.contains(&spec)\n}" },
];

/** @returns {{pass: number, fail: number, buildFailed: boolean}} */
function runSuite() {
  try {
    const out = execFileSync(
      "cargo",
      ["test", "--manifest-path", "apps/desktop/src-tauri/Cargo.toml", "chord_policy"],
      { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], cwd: repoRoot() },
    );
    return { ...tally(out), buildFailed: false };
  } catch (error) {
    const stdout = error instanceof Error && "stdout" in error ? String(error.stdout ?? "") : "";
    const stderr = error instanceof Error && "stderr" in error ? String(error.stderr ?? "") : "";
    const out = `${stdout}${stderr}`;
    return { ...tally(out), buildFailed: /could not compile|error\[E/.test(out) };
  }
}

function repoRoot() {
  const url = new URL("../../..", import.meta.url);
  return decodeURIComponent(url.pathname).replace(/^\/([A-Za-z]:)/, "$1");
}

/**
 * @param {string} text
 */
function tally(text) {
  const pass = /(\d+) passed/.exec(text);
  const fail = /(\d+) failed/.exec(text);
  return { pass: pass ? Number(pass[1]) : -1, fail: fail ? Number(fail[1]) : -1 };
}

let escaped = 0;
try {
  const baseline = runSuite();
  console.log(`baseline: pass=${baseline.pass} fail=${baseline.fail} buildFailed=${baseline.buildFailed}`);
  if (baseline.buildFailed || baseline.fail !== 0 || baseline.pass < 20) {
    console.error("baseline is not green — fix that before trusting this check");
    process.exit(1);
  }

  for (const mutation of MUTATIONS) {
    if (!ORIGINAL.includes(mutation.find)) {
      console.log(`SKIP  (anchor not found)  ${mutation.name}`);
      escaped += 1;
      continue;
    }
    let mutated = ORIGINAL.replace(mutation.find, mutation.replace);
    if (mutated === ORIGINAL) {
      console.log(`NO-OP  (mutation did not change the file)  ${mutation.name}`);
      escaped += 1;
      continue;
    }
    writeFileSync(SRC, mutated, "utf8");
    const result = runSuite();
    writeFileSync(SRC, readFileSync(BACKUP_FILE, "utf8"), "utf8");
    if (result.buildFailed) {
      console.log(`CAUGHT  (build broke)  ${mutation.name}`);
    } else if (result.fail > 0) {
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
    ? `\nall ${MUTATIONS.length} mutations caught — the fence is genuinely tested`
    : `\n${escaped} mutation(s) escaped — the fence is weaker than it looks`,
);
process.exit(escaped === 0 ? 0 : 1);
