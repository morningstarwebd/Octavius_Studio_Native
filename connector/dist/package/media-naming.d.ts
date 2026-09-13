/**
 * connector/src/package/media-naming.ts
 *
 * Deterministic package path helpers for original & baked media.
 */
export declare function sanitizeFilename(name: string): string;
export declare function hashPrefix(mediaId: string): string;
export declare function mediaPackagePath(filename: string, mediaId: string): string;
export declare function bakedPackagePath(bakeId: string): string;
export declare function packageRootName(projectName: string, sequenceId: string): string;
