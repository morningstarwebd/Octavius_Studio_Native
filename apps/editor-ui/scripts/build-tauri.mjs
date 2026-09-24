import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const out = join(root, "out");
const next = join(root, ".next");
const appHtml = join(next, "server", "app", "index.html");

const pnpm = process.platform === "win32" ? "pnpm.cmd" : "pnpm";
if (process.platform === "win32") {
  execFileSync(process.env.ComSpec ?? "cmd.exe", ["/d", "/s", "/c", "pnpm build"], { cwd: root, stdio: "inherit" });
} else {
  execFileSync(pnpm, ["build"], { cwd: root, stdio: "inherit" });
}
if (!existsSync(appHtml)) throw new Error(`Next build did not produce ${appHtml}`);
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
cpSync(join(next, "static"), join(out, "_next", "static"), { recursive: true });
cpSync(appHtml, join(out, "index.html"));
if (existsSync(join(root, "public"))) cpSync(join(root, "public"), out, { recursive: true });
if (existsSync(join(next, "server", "app", "edit.html"))) {
  mkdirSync(join(out, "edit"), { recursive: true });
  cpSync(join(next, "server", "app", "edit.html"), join(out, "edit", "index.html"));
}
console.log(`Tauri frontend artifact: ${out}`);
