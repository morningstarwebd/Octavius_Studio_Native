// Media-metadata parity: web (mediainfo.js + canonical mapper) vs native
// (ffprobe JSON + octavius_media::media_probe) on the SAME file.

import fs from "node:fs";
import path from "node:path";

const dir = process.env.PARITY_DIR ?? process.cwd();
const w = JSON.parse(fs.readFileSync(path.join(dir, "probe-web.json"), "utf8"));
const n = JSON.parse(fs.readFileSync(path.join(dir, "probe-native.json"), "utf8"));

const video = (w.streams ?? []).find((s) => s.kind === "video") ?? {};
const audio = (w.streams ?? []).find((s) => s.kind === "audio") ?? {};

const rows = [
  ["duration (ms)", w.durationMs?.value, n.durationMs],
  ["width", video.width, n.width],
  ["height", video.height, n.height],
  ["frame rate", w.frameRate?.value ?? video.frameRate?.value, n.fps],
  ["sample rate", audio.sampleRate, n.sampleRate],
  ["channels", audio.channels, n.channels],
];

const out = rows.map(([field, web, native]) => ({
  field,
  web,
  native,
  status: String(web) === String(native) ? "PASS" : "DIFFERENCE",
}));

const verdict = out.every((r) => r.status === "PASS") ? "PASS" : "DIFFERENCE";
const report = { generatedAt: new Date().toISOString(), verdict, rows: out };
fs.writeFileSync(path.join(dir, "probe-diff.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
