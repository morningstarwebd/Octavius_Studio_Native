/**
 * connector/src/types/snapshot.ts
 *
 * Standalone mirror of video-editor/src/features/editor/render/export/types.ts
 * Kept in sync manually; the connector never imports from video-editor directly
 * so it remains a standalone project. Shape is deliberately identical to
 * ExportSnapshot so a video-editor snapshot can be passed straight in.
 */
export declare const SNAPSHOT_VERSION = 2;
export declare const EVALUATOR_VERSION = 1;
export interface ExportSnapshot {
    readonly version: number;
    readonly evaluatorVersion: number;
    readonly sceneRevision: number;
    id: string;
    name: string;
    fps: number;
    width: number;
    height: number;
    /** Sequence pixel aspect (D9). Absent = square pixels. */
    pixelAspect?: {
        num: number;
        den: number;
    };
    durationMs: number;
    startFrame: number;
    endFrame: number;
    totalFrames: number;
    background: {
        type: "color" | "image";
        value: string;
    };
    tracks: ExportTrack[];
    clips: ExportClip[];
    transitions: ExportTransition[];
    keyframesByClip: Record<string, Record<string, ExportKeyframeTrack>>;
    fonts: {
        name: string;
        postScriptName: string;
        url?: string;
    }[];
    globalGrading: {
        enabled: boolean;
        params: Record<string, unknown>;
    };
}
export interface ExportTrack {
    id: string;
    type: "video" | "audio" | "text" | "caption" | "overlay" | "motion-graphic";
    group: "subtitle" | "text" | "video" | "audio";
    name: string;
    order: number;
    locked: boolean;
    muted: boolean;
    hidden: boolean;
    clipIds: string[];
}
export interface ExportClip {
    id: string;
    type: "video" | "audio" | "image" | "text" | "caption" | "transition" | "shape" | "overlay" | "colormatte" | "adjustment" | "motion-graphic";
    trackId: string;
    name: string;
    display: {
        from: number;
        to: number;
    };
    trim: {
        from: number;
        to: number;
    };
    transform: {
        x: number;
        y: number;
        scaleX: number;
        scaleY: number;
        rotate: number;
        opacity: number;
        flipX: boolean;
        flipY: boolean;
        anchorX: number;
        anchorY: number;
    };
    details: Record<string, unknown>;
    appliedEffects: {
        id: string;
        kind: string;
        params: Record<string, unknown>;
        enabled: boolean;
    }[];
    keyframeIds: string[];
    sourceFps?: number;
    sourceDuration?: number;
    isMerged?: boolean;
    mergedClipData?: ExportClip[];
}
export interface ExportTransition {
    id: string;
    kind: string;
    family: string;
    shader: string;
    outgoingClipId: string;
    incomingClipId: string | null;
    durationMs: number;
    alignment: "center" | "start" | "end";
    easing: "linear" | "ease-in" | "ease-out" | "ease-in-out" | "ease-in-out-cubic";
    params: Record<string, number>;
    resolvedControls: Record<string, number>;
    reverse: boolean;
    placement?: "IN" | "OUT" | "BETWEEN";
}
export type ExportKeyValue = number | string | boolean;
export type ExportKeyframeInterpolation = "linear" | "bezier" | "hold" | "step" | "ease-in" | "ease-out" | "ease-in-out" | "ease" | "preset" | "auto" | "auto-bezier" | "continuous" | "continuous-bezier";
export interface ExportKeyframeHandle {
    in: [number, number];
    out: [number, number];
}
/** Mirror of Rust `TypedKeyValue` (ADR D-003); authoritative when present. */
export type ExportTypedKeyValue = {
    type: "number";
    data: number;
} | {
    type: "vec2";
    data: [number, number];
} | {
    type: "vec3";
    data: [number, number, number];
} | {
    type: "color";
    data: [number, number, number, number];
} | {
    type: "bool";
    data: boolean;
} | {
    type: "choice";
    data: number;
} | {
    type: "text";
    data: string;
} | {
    type: "curve";
    data: Array<[number, number]>;
} | {
    type: "path";
    data: ExportTypedPathPoint[];
} | {
    type: "unknown";
    data: unknown;
};
export interface ExportTypedPathPoint {
    x: number;
    y: number;
    inHandle?: [number, number];
    outHandle?: [number, number];
}
export interface ExportKeyframe {
    id: string;
    /** Clip-local composition ms from clip.display.from (ADR D-001). */
    time: number;
    value: ExportKeyValue;
    interpolation: ExportKeyframeInterpolation;
    /** Typed payload; authoritative over `value` when present (ADR D-003). */
    typedValue?: ExportTypedKeyValue;
    handles?: ExportKeyframeHandle;
    outgoingInterpolation?: ExportKeyframeInterpolation;
    incomingInterpolation?: ExportKeyframeInterpolation;
    outHandle?: [number, number];
    inHandle?: [number, number];
    presetId?: string;
    presetParams?: Record<string, number>;
}
export interface ExportKeyframeTrack {
    property: string;
    keyframes: ExportKeyframe[];
    defaultValue: number;
    valueTypeName?: string;
}
