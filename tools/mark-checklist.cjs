const fs = require("node:fs");

const CHECKLIST = "agent_browser_checklist.md";
const PROGRESS = "agent_browser_progress.md";

const TICK = "\u2705";

/**
 * Mark a checklist item complete in both places: the inline `- **Status:**`
 * line that follows its `- **Verify:**` bullet, and the summary table row.
 *
 * @param {string} id e.g. "C5"
 * @param {string} note the new inline status text ("" keeps it terse)
 * @param {number} total
 */
function complete(id, note, total) {
  const lines = fs.readFileSync(CHECKLIST, "utf8").split(/\r?\n/);
  let rowDone = false;
  let inlineDone = false;

  for (let i = 0; i < lines.length; i += 1) {
    if (lines[i].startsWith(`| ${id} |`)) {
      lines[i] = lines[i].replace(/\|\s*NOT STARTED\s*\|\s*$/, `| ${TICK} COMPLETE |`);
      rowDone = lines[i].includes("COMPLETE");
    }
  }

  // Inline status: find this item's heading, then the first `- **Status:**`
  // line inside its block (stopping at the next `###`).
  const start = findHeading(lines, id);
  if (start !== -1) {
    for (let j = start + 1; j < lines.length; j += 1) {
      if (/^### /.test(lines[j])) break;
      if (lines[j].startsWith("- **Status:**")) {
        lines[j] = note ? `- **Status:** ${TICK} COMPLETE — ${note}` : `- **Status:** ${TICK} COMPLETE`;
        inlineDone = true;
        break;
      }
    }
  }

  const done = lines.filter((l) => /^\| C\d+ \|/.test(l) && l.includes("COMPLETE")).length;
  for (let i = 0; i < lines.length; i += 1) {
    if (lines[i].startsWith("**46 items.")) {
      lines[i] = `**${total} items. ${done} complete. 0 in progress.**`;
    }
  }
  fs.writeFileSync(CHECKLIST, lines.join("\n"), "utf8");
  console.log(`  row=${rowDone ? "ok" : "MISS"} inline=${inlineDone ? "ok" : "MISS"} total=${done}/${total}`);
}

/**
 * The 1-based-ish index of the `### Cn` heading line, or -1.
 * @param {string[]} lines
 * @param {string} id
 */
function findHeading(lines, id) {
  for (let i = 0; i < lines.length; i += 1) {
    if (lines[i].startsWith(`### ${id}.`) || lines[i].startsWith(`### ${id} `)) return i;
  }
  return -1;
}

const [, , id, note] = process.argv;
complete(id, note ?? "", 46);
