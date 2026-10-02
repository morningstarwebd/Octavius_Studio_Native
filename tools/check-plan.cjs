const { readFileSync } = require("node:fs");

const path = process.argv[2] ?? "agent_browser_work.md";
const text = readFileSync(path, "utf8");
const lines = text.split(/\r?\n/);

const fences = (text.match(/^```/gm) ?? []).length;
const corrections = (text.match(/^\| \d+ \| \*\*/gm) ?? []).length;
const bytes = readFileSync(path);
const nonAscii = bytes.filter((b) => b > 127).length;

console.log(`  ${path}`);
console.log(`  lines:            ${lines.length}`);
console.log(`  fences:           ${fences} ${fences % 2 === 0 ? "(balanced)" : "(UNBALANCED)"}`);
console.log(`  corrections:      ${corrections}`);
console.log(`  non-ascii bytes:  ${nonAscii}`);
console.log(`  trailing newline: ${text.endsWith("\n") ? "yes" : "NO"}`);

if (fences % 2 !== 0) {
  console.log("\n  FAIL: unbalanced code fences");
  process.exit(1);
}
