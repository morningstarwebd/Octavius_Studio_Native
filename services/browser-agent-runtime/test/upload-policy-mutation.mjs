// Mutation check for `upload_policy.rs`.
//
// `browser_upload` is the only tool that reads the local filesystem and hands
// the result to a remote website — Risk 6 in the plan. Its fence must be tested
// the same way `chord_policy`'s is: by shrinking it and watching the suite
// notice. Every mutation here removes a check, widens a list, or inverts an
// ordering, because those are the directions that matter.
//
// Run: node test/upload-policy-mutation.mjs   (not part of `pnpm test`; it edits Rust)

import { readFileSync, writeFileSync, rmSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const SRC = fileURLToPath(
  new URL("../../../apps/desktop/src-tauri/src/browser/upload_policy.rs", import.meta.url),
);
const ORIGINAL = readFileSync(SRC, "utf8");

// A REAL backup on disk, written before any mutation. An earlier version kept
// the pristine copy only in memory, so an interrupted run left the source
// permanently mutated — which is exactly how a containment check went missing
// once already. Restore from this file, never from an in-memory copy.
const BACKUP_FILE = `${SRC}.orig`;
writeFileSync(BACKUP_FILE, ORIGINAL, "utf8");

const CONTAINMENT = `    if !canonical_path.starts_with(&canonical_root) {
        return Err("UPLOAD_PATH_REJECTED: outside the controlled root".into());
    }
`;

const MUTATIONS = [
  {
    name: "containment check removed (any file on disk is uploadable)",
    find: CONTAINMENT,
    replace: "",
  },
  {
    name: "containment check inverted (only files OUTSIDE the root pass)",
    find: CONTAINMENT,
    replace: `    if canonical_path.starts_with(&canonical_root) {
        return Err("UPLOAD_PATH_REJECTED: outside the controlled root".into());
    }
`,
  },
  {
    name: "canonicalisation skipped on the candidate (traversal escapes)",
    find: `    let canonical_path = path
        .canonicalize()
        .map_err(|error| format!("UPLOAD_PATH_REJECTED: {error}"))?;`,
    replace: "    let canonical_path = path.to_path_buf();",
  },
  {
    name: "extension allow-list check removed",
    find: `    if !UPLOAD_ALLOWED_EXTENSIONS.contains(&extension.as_str()) {
        return Err(format!("UPLOAD_TYPE_REJECTED: .{extension} is not uploadable"));
    }
`,
    replace: "",
  },
  {
    name: "content-signature check removed (renamed payloads pass)",
    find: "    check_content(&canonical_path, &extension)?;\n",
    replace: "",
  },
  {
    name: "content-signature check always passes",
    find: `    if signatures
        .1
        .iter()
        .any(|signature| read >= signature.len() && &header[..signature.len()] == *signature)
    {
        return Ok(());
    }`,
    replace: "    let _ = (signatures, read, header);\n    return Ok(());",
  },
  {
    name: "svg added to the allow-list",
    find: '    "png", "jpg",',
    replace: '    "svg", "png", "jpg",',
  },
  {
    name: "exe added to the allow-list",
    find: '    "png", "jpg",',
    replace: '    "exe", "png", "jpg",',
  },
  {
    name: "zip added to the allow-list",
    find: '    "png", "jpg",',
    replace: '    "zip", "png", "jpg",',
  },
  {
    name: "png dropped from the allow-list",
    find: '    "png", ', replace: "",
  },
  {
    name: "size cap raised 200 MB -> 2 GiB",
    find: "pub const MAX_UPLOAD_BYTES: u64 = 200 * 1024 * 1024;",
    replace: "pub const MAX_UPLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;",
  },
  {
    name: "size cap check removed entirely",
    find: `    if size > MAX_UPLOAD_BYTES {
        return Err(format!("UPLOAD_TOO_LARGE: {size} > {MAX_UPLOAD_BYTES}"));
    }
`,
    replace: "",
  },
  {
    name: "empty-file check removed",
    find: `    if size < MIN_UPLOAD_BYTES {
        return Err("UPLOAD_EMPTY".into());
    }
`,
    replace: "",
  },
  {
    name: "regular-file check removed (a directory becomes uploadable)",
    find: `    if !metadata.is_file() {
        return Err("UPLOAD_PATH_REJECTED: not a regular file".into());
    }
`,
    replace: "",
  },
  {
    name: "extension lowercasing removed (uppercase bypasses the list)",
    find: '.unwrap_or("")\n        .to_ascii_lowercase();',
    replace: '.unwrap_or("");',
  },
  {
    name: "error code renamed to a DOWNLOAD_ prefix",
    find: 'return Err("UPLOAD_EMPTY".into());',
    replace: 'return Err("DOWNLOAD_EMPTY".into());',
  },
];

function repoRoot() {
  const url = new URL("../../..", import.meta.url);
  return decodeURIComponent(url.pathname).replace(/^\/([A-Za-z]:)/, "$1");
}

/** @returns {{pass: number, fail: number, buildFailed: boolean}} */
function runSuite() {
  try {
    const out = execFileSync(
      "cargo",
      ["test", "--manifest-path", "apps/desktop/src-tauri/Cargo.toml", "upload_policy"],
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
  if (baseline.buildFailed || baseline.fail !== 0 || baseline.pass < 15) {
    console.error("baseline is not green — fix that before trusting this check");
    process.exit(1);
  }

  for (const mutation of MUTATIONS) {
    if (!ORIGINAL.includes(mutation.find)) {
      console.log(`SKIP  (anchor not found)  ${mutation.name}`);
      escaped += 1;
      continue;
    }
    const mutated = ORIGINAL.replace(mutation.find, mutation.replace);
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
    ? `\nall ${MUTATIONS.length} mutations caught — the upload fence is genuinely tested`
    : `\n${escaped} mutation(s) escaped — the upload fence is weaker than it looks`,
);
process.exit(escaped === 0 ? 0 : 1);
