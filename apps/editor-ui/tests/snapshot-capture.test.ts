/**
 * U1 (Snapshot false-success): the toolbar Snapshot button used to be
 * `onClick={() => {}}` — a silent no-op. The shared capture core must
 * report success ONLY after the ingest confirms the asset, and every
 * failure path (no frame, declined/failed ingest, empty report) must
 * surface an explicit error instead.
 *
 * Runs under the repo harness: node --import tsx --test tests/*.test.ts
 */
import { describe, it } from "node:test";
import { takeSnapshot } from "../src/features/editor/snapshot-capture";
import { expect } from "./helpers/expect";

const fakeFile = () => new File(["png-bytes"], "snapshot-1.png", { type: "image/png" });

describe("takeSnapshot honesty contract", () => {
	it("reports success only after the ingest confirms the asset", async () => {
		let uploadedFile: File | undefined;
		const result = await takeSnapshot({
			captureFrame: async () => fakeFile(),
			upload: async (file) => {
				uploadedFile = file;
				return { uploaded: [{ id: "asset-1" }], failed: [] };
			},
		});
		expect(result.ok).toBe(true);
		if (result.ok) expect(result.fileName).toBe("snapshot-1.png");
		expect(uploadedFile?.name).toBe("snapshot-1.png");
	});

	it("no preview frame: explicit failure, ingest never attempted", async () => {
		let uploadCalled = false;
		const result = await takeSnapshot({
			captureFrame: async () => null,
			upload: async () => {
				uploadCalled = true;
				return { uploaded: [{}], failed: [] };
			},
		});
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toContain("no preview frame");
		expect(uploadCalled).toBe(false);
	});

	it("a throwing capture is treated as no frame, not a crash", async () => {
		const result = await takeSnapshot({
			captureFrame: async () => {
				throw new Error("readback exploded");
			},
			upload: async () => ({ uploaded: [{}], failed: [] }),
		});
		expect(result.ok).toBe(false);
	});

	it("declined/failed ingest propagates its reason", async () => {
		const result = await takeSnapshot({
			captureFrame: async () => fakeFile(),
			upload: async () => ({
				uploaded: [],
				failed: [{ reason: "native importer unavailable" }],
			}),
		});
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toBe("native importer unavailable");
	});

	it("an empty report (nothing uploaded, nothing failed) is still a failure", async () => {
		const result = await takeSnapshot({
			captureFrame: async () => fakeFile(),
			upload: async () => ({ uploaded: [], failed: [] }),
		});
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toContain("not added to media");
	});

	it("a throwing ingest surfaces its message", async () => {
		const result = await takeSnapshot({
			captureFrame: async () => fakeFile(),
			upload: async () => {
				throw new Error("disk full");
			},
		});
		expect(result.ok).toBe(false);
		if (!result.ok) expect(result.error).toBe("disk full");
	});
});
