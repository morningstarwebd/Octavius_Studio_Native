// Fetches a pinned Chrome-for-Testing build into <repo>/chromium/ so the
// Tauri stager can bundle an Octavius-owned browser runtime.
// Usage: node scripts/fetch-chromium.mjs [--revision <milestone>] [--force]
// Default pin is recorded in chromium.manifest.json after download.
import { createWriteStream, existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { execSync } from "node:child_process";

const repo = fileURLToPath(new URL("../../..", import.meta.url));
const outDir = join(repo, "chromium");
const manifestPath = join(repo, "chromium.manifest.json");
const args = process.argv.slice(2);
const force = args.includes("--force");
const revIndex = args.indexOf("--revision");
const milestone = revIndex >= 0 ? args[revIndex + 1] : "131.0.6778.264";

if (existsSync(join(outDir, process.platform === "win32" ? "chrome.exe" : "chrome")) && !force) {
  console.log(`Owned Chromium already staged at ${outDir} (use --force to re-fetch).`);
  process.exit(0);
}

// Resolve the exact download URL for the pinned version.
//
// The Chrome-for-Testing project retired
// `latest-patch-versions-per-milestone.json` (it now 404s), which is what this
// script used to call — so `fetch:chromium` failed at the first request and no
// Chromium could ever be staged. `known-good-versions-with-downloads.json` is
// the surviving endpoint and carries every published version *with* its download
// URLs, so the lookup is a direct lookup rather than a resolution step.
//
// The pin is unchanged and still honoured exactly: an exact version match is
// required, and a missing pin is a hard error rather than a silent upgrade. A
// browser that silently drifts to "newest" is how a perception regression
// becomes unreproducible.
const PLATFORM = process.platform === "win32" ? "win64" : process.platform === "darwin" ? "mac-x64" : "linux64";
const CATALOG = "https://googlechromelabs.github.io/chrome-for-testing/known-good-versions-with-downloads.json";
console.log(`Resolving pinned Chromium ${milestone} (${PLATFORM}) via ${CATALOG}`);

const catalog = await fetch(CATALOG).then((r) => {
  if (!r.ok) throw new Error(`version catalog ${r.status} at ${CATALOG}`);
  return r.json();
});
const entry = (catalog?.versions ?? []).find((v) => v.version === milestone);
if (!entry) {
  const available = (catalog?.versions ?? []).slice(-1)[0]?.version ?? "none";
  throw new Error(
    `pinned Chromium ${milestone} is not in the Chrome-for-Testing catalog ` +
      `(newest published: ${available}). Refusing to silently download a different ` +
      `version: a browser that drifts makes a perception regression unreproducible. ` +
      `Update the pin deliberately, with a note about what changed.`,
  );
}
const download = (entry.downloads?.chrome ?? []).find((d) => d.platform === PLATFORM);
if (!download) {
  throw new Error(`Chrome-for-Testing ${milestone} has no ${PLATFORM} build`);
}
const version = entry.version;
const url = download.url;
console.log(`Downloading Chrome-for-Testing ${version} (${PLATFORM})`);

rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });
const zipPath = join(outDir, "chrome.zip");
await new Promise((resolve, reject) => {
  fetch(url).then(async (res) => {
    if (!res.ok || !res.body) return reject(new Error(`download ${res.status}`));
    const out = createWriteStream(zipPath);
    const reader = res.body.getReader();
    const pump = async () => {
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        out.write(value);
      }
      out.end(resolve);
    };
    pump().catch(reject);
  }).catch(reject);
});
try {
  execSync(`powershell -NoProfile -Command "Expand-Archive -Path '${zipPath}' -DestinationPath '${outDir}' -Force"`, { stdio: "inherit" });
} catch {
  execSync(`unzip -o "${zipPath}" -d "${outDir}"`, { stdio: "inherit" });
}
// Flatten chrome-<platform>/ inner dir if present.
import { readdirSync, renameSync } from "node:fs";
for (const entry of readdirSync(outDir)) {
  const full = join(outDir, entry);
  if (entry.startsWith("chrome-") && !entry.endsWith(".zip")) {
    for (const inner of readdirSync(full)) renameSync(join(full, inner), join(outDir, inner));
    rmSync(full, { recursive: true, force: true });
  }
}
try { (await import("node:fs")).rmSync(zipPath, { force: true }); } catch {}
writeFileSync(manifestPath, JSON.stringify({ version, milestone, platform: PLATFORM, fetchedAt: new Date().toISOString() }, null, 2));
console.log(`Owned Chromium ${version} staged at ${outDir}`);
