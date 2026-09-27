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

// Resolve the exact download URL via the Chrome-for-Testing availability API.
const api = `https://googlechromelabs.github.io/chrome-for-testing/latest-patch-versions-per-milestone.json`;
console.log(`Resolving Chromium milestone ${milestone} via ${api}`);
const data = await fetch(api).then((r) => {
  if (!r.ok) throw new Error(`version API ${r.status}`);
  return r.json();
});
const version = data?.milestones?.[milestone]?.version ?? milestone;
const platform = process.platform === "win32" ? "win64" : process.platform === "darwin" ? "mac-x64" : "linux64";
const url = `https://storage.googleapis.com/chrome-for-testing-public/${version}/${platform}/chrome-${platform}.zip`;
console.log(`Downloading Chrome-for-Testing ${version} (${platform})`);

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
writeFileSync(manifestPath, JSON.stringify({ version, milestone, platform, fetchedAt: new Date().toISOString() }, null, 2));
console.log(`Owned Chromium ${version} staged at ${outDir}`);
