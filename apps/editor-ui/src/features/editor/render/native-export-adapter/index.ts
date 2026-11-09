// Split module entry point (mechanical restructure — public API unchanged).
/**
 * native-export-adapter.ts — Bridge between video editor and native export runtime
 *
 * Checks if the Rust native export runtime is running locally,
 * submits the export snapshot, and streams progress.
 *
 * Returns null if the runtime is not available (caller reports native-unavailable).
 */
export {
	getRuntimeWsUrl,
	getRuntimeHttpUrl,
	getRuntimeBuildLabel,
	setRuntimeBuildLabel,
	uploadAsset,
	collectBlobUrls,
	uploadAllAssets,
	replaceBlobUrls,
} from "./part_01";
export {
	convertSnapshot,
	isNativeRuntimeAvailable,
	tryNativeExport,
} from "./part_02";
export type {
	NativeExportProgress,
	NativeExportResult,
} from "./part_02";
