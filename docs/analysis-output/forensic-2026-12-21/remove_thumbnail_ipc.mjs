// Remove the unused thumbnail IPC surface by anchored line ranges.
// Fails loudly if any anchor is missing or ambiguous.
import { readFileSync, writeFileSync } from "node:fs";

const REPO = "D:/Octavius_Studio_Native";
let failures = 0;

function splice(file, ranges) {
  const abs = `${REPO}/${file}`;
  const lines = readFileSync(abs, "utf8").split(/\r?\n/);
  // ranges: [{start: predicate on line, end: predicate, label}]
  const out = [...lines];
  const removals = [];
  for (const r of ranges) {
    const starts = [];
    for (let i = 0; i < out.length; i++) if (r.start(out[i], i)) starts.push(i);
    if (starts.length !== 1) { console.log(`ANCHOR ${r.label}: expected 1 start, got ${starts.length}`); failures++; continue; }
    const s = starts[0];
    let e = -1;
    for (let i = s; i < out.length; i++) if (r.end(out[i], i)) { e = i; break; }
    if (e < 0) { console.log(`ANCHOR ${r.label}: no end`); failures++; continue; }
    removals.push({ s, e, label: r.label });
  }
  removals.sort((a, b) => b.s - a.s);
  for (const r of removals) out.splice(r.s, r.e - r.s + 1);
  writeFileSync(abs, out.join("\n"));
  console.log(`${file}: removed ${removals.map((r) => `${r.label}@${r.s + 1}-${r.e + 1}`).join(", ")}`);
}

splice("apps/editor-ui/src/features/editor/bridge/native-media-client.ts", [
  { label: "iface", start: (l) => l.includes("Thumbnail PNG path for an imported asset"), end: (l) => l.includes("): Promise<string | null>;") },
  { label: "impl", start: (l) => l.includes("asset_id`/`time_ms`/`out_dir` on Rust"), end: (l, i) => l.trim() === ")," },
]);
splice("apps/desktop/src-tauri/src/commands/media.rs", [
  { label: "cmd", start: (l) => l.includes("Extract a single-frame thumbnail PNG"), end: (l) => l.includes('map_err(|e| format!("thumbnail worker failed') },
]);
// the command's closing brace is the line after the map_err line; handle it explicitly
{
  const abs = `${REPO}/apps/desktop/src-tauri/src/commands/media.rs`;
  const lines = readFileSync(abs, "utf8").split(/\r?\n/);
  const i = lines.findIndex((l) => l.includes('map_err(|e| format!("thumbnail worker failed'));
  if (i >= 0 && lines[i + 1].trim() === "}") { lines.splice(i + 1, 1); writeFileSync(abs, lines.join("\n")); console.log("media.rs: removed closing brace"); }
  else { console.log("media.rs: closing brace not found as expected"); failures++; }
}
splice("apps/desktop/src-tauri/src/app.rs", [
  { label: "reg", start: (l) => l.trim() === "octavius_extract_thumbnail,", end: (l) => l.trim() === "octavius_extract_thumbnail," },
]);
splice("verify/bridge-wiring-allowlist.json", [
  { label: "allow", start: (l) => l.includes('"octavius_extract_thumbnail": {'), end: (l) => l.trim() === "}," },
]);
splice("apps/editor-ui/tests/native-media-client-contract.test.ts", [
  { label: "test", start: (l) => l.includes('test("extractThumbnail sends camelCase'), end: (l) => l.trim() === "});" },
  { label: "offshell", start: (l) => l.includes('client.extractThumbnail("a", 0, "/tmp")'), end: (l) => l.includes('client.extractThumbnail("a", 0, "/tmp")') },
]);
console.log(failures === 0 ? "ALL REMOVALS OK" : `FAILURES: ${failures}`);
