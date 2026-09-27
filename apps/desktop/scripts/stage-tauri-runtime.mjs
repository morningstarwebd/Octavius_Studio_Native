import { cpSync, existsSync, mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const desktop = fileURLToPath(new URL("..", import.meta.url));
const repo = fileURLToPath(new URL("../../..", import.meta.url));
const resources = join(desktop, "src-tauri", "runtime-resources");
const releaseResources = join(desktop, "src-tauri", "target", "release", "resources");
const browserSource = join(repo, "services", "browser-agent-runtime");
const makraSource = join(repo, "services", "makra");
const chromiumSource = join(repo, "chromium");
const chromiumManifest = join(repo, "chromium.manifest.json");

if (!existsSync(browserSource) || !existsSync(makraSource)) throw new Error("Browser or Makra runtime source is missing");
rmSync(resources, { recursive: true, force: true });
mkdirSync(resources, { recursive: true });
cpSync(process.execPath, join(resources, process.platform === "win32" ? "node.exe" : "node"));
cpSync(join(browserSource, "src"), join(resources, "browser-agent-runtime", "src"), { recursive: true });
cpSync(join(browserSource, "package.json"), join(resources, "browser-agent-runtime", "package.json"));
cpSync(join(makraSource, "src"), join(resources, "makra", "src"), { recursive: true });
cpSync(join(makraSource, "vendor"), join(resources, "makra", "vendor"), { recursive: true });
cpSync(join(makraSource, "package.json"), join(resources, "makra", "package.json"));
if (existsSync(chromiumSource)) {
  cpSync(chromiumSource, join(resources, "chromium"), { recursive: true });
} else if (process.env.OCTAVIUS_REQUIRE_CHROMIUM === "1") {
  throw new Error("Owned Chromium is missing (chromium/ not staged). Run pnpm fetch:chromium first.");
} else {
  console.warn("Tauri runtime resources: owned Chromium not staged yet (chromium/ missing) — browser will report BROWSER_RUNTIME_UNAVAILABLE until `pnpm fetch:chromium` runs.");
}
if (existsSync(chromiumManifest)) {
  cpSync(chromiumManifest, join(resources, "chromium.manifest.json"));
}
rmSync(releaseResources, { recursive: true, force: true });
mkdirSync(releaseResources, { recursive: true });
cpSync(resources, releaseResources, { recursive: true });
console.log(`Tauri runtime resources: ${resources}`);
console.log(`Tauri no-bundle resources: ${releaseResources}`);
