import { cpSync, existsSync, mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const desktop = fileURLToPath(new URL("..", import.meta.url));
const repo = fileURLToPath(new URL("../../..", import.meta.url));
const resources = join(desktop, "src-tauri", "runtime-resources");
const releaseResources = join(desktop, "src-tauri", "target", "release", "resources");
const browserSource = join(repo, "services", "browser-agent-runtime");
const makraSource = join(repo, "services", "makra");

if (!existsSync(browserSource) || !existsSync(makraSource)) throw new Error("Browser or Makra runtime source is missing");
rmSync(resources, { recursive: true, force: true });
mkdirSync(resources, { recursive: true });
cpSync(process.execPath, join(resources, process.platform === "win32" ? "node.exe" : "node"));
cpSync(join(browserSource, "src"), join(resources, "browser-agent-runtime", "src"), { recursive: true });
cpSync(join(browserSource, "package.json"), join(resources, "browser-agent-runtime", "package.json"));
cpSync(join(makraSource, "src"), join(resources, "makra", "src"), { recursive: true });
cpSync(join(makraSource, "vendor"), join(resources, "makra", "vendor"), { recursive: true });
cpSync(join(makraSource, "package.json"), join(resources, "makra", "package.json"));
rmSync(releaseResources, { recursive: true, force: true });
mkdirSync(releaseResources, { recursive: true });
cpSync(resources, releaseResources, { recursive: true });
console.log(`Tauri runtime resources: ${resources}`);
console.log(`Tauri no-bundle resources: ${releaseResources}`);
