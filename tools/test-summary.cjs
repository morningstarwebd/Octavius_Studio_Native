const { execFileSync } = require("node:child_process");

/**
 * Print a compact failure report for the worker test suite.
 * Exit code is intentionally ignored — a red suite is the interesting case.
 */
function run() {
  try {
    const out = execFileSync("pnpm", ["--dir", "services/browser-agent-runtime", "test"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      shell: true,
    });
    return out;
  } catch (error) {
    const stdout = error && error.stdout ? String(error.stdout) : "";
    const stderr = error && error.stderr ? String(error.stderr) : "";
    return `${stdout}${stderr}`;
  }
}

const out = run();
const lines = out.split(/\r?\n/);
const start = lines.findIndex((l) => l.includes("failing tests"));

for (const line of lines.filter((l) => /^\S+ (tests|pass|fail) \d+/.test(l.trim()))) {
  console.log(`  ${line.trim()}`);
}

if (start !== -1) {
  console.log("");
  for (const line of lines) {
    if (/^✖ /.test(line)) console.log(`  ${line.trim().slice(0, 130)}`);
  }
  console.log("");
  for (const line of lines.slice(start, start + 400)) {
    if (/^test at |AssertionError|Error:|actual:|expected:|^\s*[+-] /.test(line)) {
      console.log(`  ${line.trim().slice(0, 130)}`);
    }
  }
} else {
  console.log("\n  ALL GREEN");
}
