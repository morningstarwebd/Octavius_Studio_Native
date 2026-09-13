/** Time conversion helpers — single source of truth for ms ↔ frames. */
export declare function msToFrames(ms: number, fps: number): number;
export declare function framesToMs(frames: number, fps: number): number;
export declare function formatSrtTime(ms: number): string;
export declare function isNtscFps(fps: number): boolean;
export declare function xmemlTimebase(fps: number): number;
