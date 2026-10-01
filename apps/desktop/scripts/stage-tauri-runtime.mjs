import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, cpSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * Runtime-resource staging + drift guard.
 *
 * The browser worker source lives in `services/browser-agent-runtime/src` and
 * is COPIED into `src-tauri/runtime-resources/` for shipping. Two copies of the
 * same worker is a real hazard: they already drifted once (a header edit landed
 * in one copy only), which means a release could ship a worker that does not
 * match the code it was tested against.
 *
 * This script therefore does two things:
 *   1. verifies the staged copy is byte-identical to the source
 *      (OCTAVIUS_REQUIRE_RUNTIME_SYNC=1 makes a mismatch a hard build failure)
 *   2. re-stages from source, so the staged copy can never lag
 */
const desktop = fileURLToPath(new URL("..", import.meta.url));
const repo = fileURLToPath(new URL("../../..", import.meta.url));
const resources = join(desktop, "src-tauri", "runtime-resources");
const releaseResources = join(
	desktop,
	"src-tauri",
	"target",
	"release",
	"resources",
);
const browserSource = join(repo, "services", "browser-agent-runtime");
const chromiumSource = join(repo, "chromium");
const chromiumManifest = join(repo, "chromium.manifest.json");

const requireSync = process.env.OCTAVIUS_REQUIRE_RUNTIME_SYNC === "1";

function walk(dir, out = []) {
	if (!existsSync(dir)) return out;
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		if (statSync(full).isDirectory()) walk(full, out);
		else out.push(full);
	}
	return out;
}

function sha256(file) {
	return createHash("sha256").update(readFileSync(file)).digest("hex");
}

/**
 * Compare staged runtime files against their source. Returns a list of
 * human-readable drift descriptions (empty when identical).
 */
export function findRuntimeDrift() {
	const pairs = [
		{
			label: "browser-agent-runtime",
			src: join(browserSource, "src"),
			staged: join(resources, "browser-agent-runtime", "src"),
		},
	];
	const drift = [];
	for (const { label, src, staged } of pairs) {
		const srcFiles = walk(src);
		for (const file of srcFiles) {
			const rel = relative(src, file);
			const stagedFile = join(staged, rel);
			if (!existsSync(stagedFile)) {
				drift.push(`${label}: missing staged file ${rel}`);
				continue;
			}
			if (sha256(file) !== sha256(stagedFile)) {
				drift.push(`${label}: ${rel} differs from source`);
			}
		}
		// A staged file with no source is also drift (an orphan from an old copy).
		for (const file of walk(staged)) {
			const rel = relative(staged, file);
			if (!existsSync(join(src, rel))) {
				drift.push(`${label}: staged file ${rel} has no source`);
			}
		}
	}
	return drift;
}

if (!existsSync(browserSource))
	throw new Error("Browser runtime source is missing");

const drift = findRuntimeDrift();
if (drift.length) {
	const detail = drift.map((d) => `  - ${d}`).join("\n");
	if (requireSync) {
		// BUILD FAILS: a release must never ship a worker that differs from the
		// source it was tested against.
		throw new Error(
			`Runtime drift between source and staged resources:\n${detail}\n` +
				"Re-run this script to re-stage from source.",
		);
	}
	console.warn(
		`Tauri runtime resources: re-staging ${drift.length} drifted file(s):\n${detail}`,
	);
}

rmSync(resources, { recursive: true, force: true });
mkdirSync(resources, { recursive: true });
cpSync(process.execPath, join(resources, process.platform === "win32" ? "node.exe" : "node"));
cpSync(join(browserSource, "src"), join(resources, "browser-agent-runtime", "src"), { recursive: true });
cpSync(join(browserSource, "package.json"), join(resources, "browser-agent-runtime", "package.json"));
if (existsSync(chromiumSource)) {
	cpSync(chromiumSource, join(resources, "chromium"), { recursive: true });
} else if (process.env.OCTAVIUS_REQUIRE_CHROMIUM === "1") {
	throw new Error(
		"Owned Chromium is missing (chromium/ not staged). Run pnpm fetch:chromium first.",
	);
} else {
	console.warn(
		"Tauri runtime resources: owned Chromium not staged yet (chromium/ missing) — browser will report BROWSER_RUNTIME_UNAVAILABLE until `pnpm fetch:chromium` runs.",
	);
}
if (existsSync(chromiumManifest)) {
	cpSync(chromiumManifest, join(resources, "chromium.manifest.json"));
}
rmSync(releaseResources, { recursive: true, force: true });
mkdirSync(releaseResources, { recursive: true });
cpSync(resources, releaseResources, { recursive: true });

const remaining = findRuntimeDrift();
if (remaining.length) {
	throw new Error(
		`Staged runtime still differs from source after staging:\n${remaining
			.map((d) => `  - ${d}`)
			.join("\n")}`,
	);
}
console.log(`Tauri runtime resources: ${resources}`);
console.log(`Tauri no-bundle resources: ${releaseResources}`);
console.log("Runtime drift check: source and staged copies are identical.");
