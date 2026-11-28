// Auto-generated from protocol-schema/messages.schema.json
// Do not edit manually — regenerate with scripts/generate-types.sh

export type Capability =
  | 'export.submit'
  | 'export.cancel'
  | 'export.pause'
  | 'gpu.acceleration'
  | 'hw.encoding'
  | 'h265.encoding'
  | 'vp9.encoding';

export type HandshakeStatus =
  | 'ok'
  | 'protocol_mismatch'
  | 'capability_mismatch'
  | 'schema_unsupported';

export type Phase =
  | 'preparing'
  | 'decoding'
  | 'rendering'
  | 'encoding'
  | 'muxing'
  | 'finalizing';

export type VideoCodec = 'h264' | 'h265' | 'vp9';
export type Container = 'mp4' | 'webm';
export type Quality = 'low' | 'medium' | 'high' | 'ultra';
export type ColorRange = 'full' | 'limited';

export interface HandshakeRequest {
  type: 'handshake.request';
  protocol_version: string;
  client_id: string;
  editor_version: string;
  schema_versions: number[];
  latest_schema_version: number;
  required_capabilities: Capability[];
  preferred_capabilities: Capability[];
}

export interface HandshakeResponse {
  type: 'handshake.response';
  protocol_version: string;
  runtime_version: string;
  status: HandshakeStatus;
  supported_schema_versions: number[];
  preferred_schema_version: number;
  supported_capabilities: Capability[];
  unsupported_capabilities: Capability[];
  missing_required?: Capability[];
  message?: string;
}

export interface ExportSettings {
  width: number;
  height: number;
  fps: number;
  codec: VideoCodec;
  container: Container;
  quality: Quality;
  color_range: ColorRange;
}

export interface ExportSubmit {
  type: 'export.submit';
  job_id: string;
  schema_version: number;
  project_snapshot: ExportSnapshot;
  export_settings: ExportSettings;
  output_path: string;
}

export interface ExportAccepted {
  type: 'export.accepted';
  job_id: string;
  status: string;
}

export interface ExportRejected {
  type: 'export.rejected';
  job_id: string;
  reason: string;
  message: string;
  recoverable: boolean;
}

export interface ExportProgress {
  type: 'export.progress';
  job_id: string;
  phase: Phase;
  percent: number;
  frame_index: number;
  total_frames: number;
  message: string;
}

export interface ExportCompleted {
  type: 'export.completed';
  job_id: string;
  output_path: string;
  duration_ms: number;
}

export interface ExportFailed {
  type: 'export.failed';
  job_id: string;
  error_code: string;
  message: string;
  recoverable: boolean;
}

export interface ExportCancel {
  type: 'export.cancel';
  job_id: string;
}

// Snapshot types (from snapshot.schema.json)
export interface ExportSnapshot {
  version: number;
  evaluator_version: number;
  scene_revision: number;
  id: string;
  name: string;
  fps: number;
  width: number;
  height: number;
  duration_ms: number;
  start_frame: number;
  end_frame: number;
  total_frames: number;
  background: { type: 'color' | 'image'; value: string };
  tracks: ExportTrack[];
  clips: ExportClip[];
  transitions: ExportTransition[];
  keyframes_by_clip: Record<string, Record<string, ExportKeyframeTrack>>;
  fonts: Font[];
  global_grading: GlobalGrading;
}

export interface ExportTrack {
  id: string;
  type: string;
  group: string;
  name: string;
  order: number;
  locked: boolean;
  muted: boolean;
  hidden: boolean;
  clip_ids: string[];
}

export interface ExportClip {
  id: string;
  type: string;
  track_id: string;
  name: string;
  display: TimeRange;
  trim: TimeRange;
  transform: Transform;
  details: Record<string, unknown>;
  applied_effects: Effect[];
  keyframe_ids: string[];
  source_fps?: number;
  source_duration?: number;
  is_merged?: boolean;
  merged_clip_data?: ExportClip[];
}

export interface TimeRange {
  from: number;
  to: number;
}

export interface Transform {
  x: number;
  y: number;
  scale_x: number;
  scale_y: number;
  rotate: number;
  opacity: number;
  flip_x: boolean;
  flip_y: boolean;
  anchor_x: number;
  anchor_y: number;
}

export interface Effect {
  id: string;
  kind: string;
  params: Record<string, unknown>;
  enabled: boolean;
}

export interface ExportTransition {
  id: string;
  kind: string;
  outgoing_clip_id: string;
  incoming_clip_id?: string;
  duration_ms: number;
  alignment: 'center' | 'start' | 'end';
  easing: 'linear' | 'ease-in' | 'ease-out' | 'ease-in-out' | 'ease-in-out-cubic';
  params: Record<string, number>;
  reverse: boolean;
}

/** Additive typed payload (ADR D-003); authoritative over `value` when present. */
export type TypedKeyValue =
  | { type: 'number'; data: number }
  | { type: 'vec2'; data: [number, number] }
  | { type: 'vec3'; data: [number, number, number] }
  | { type: 'color'; data: [number, number, number, number] }
  | { type: 'bool'; data: boolean }
  | { type: 'choice'; data: number }
  | { type: 'text'; data: string }
  | { type: 'curve'; data: Array<[number, number]> }
  | { type: 'path'; data: unknown[] }
  | { type: string; data: unknown };

export interface ExportKeyframeTrack {
  property: string;
  keyframes: Keyframe[];
  default_value: number;
  value_type_name?: string;
}

export interface Keyframe {
  id: string;
  /** Clip-local composition ms from clip.display.from (ADR D-001). */
  time: number;
  /** Scalar compatibility projection; never authoritative over typed_value. */
  value: number;
  interpolation: 'linear' | 'ease' | 'step' | 'bezier';
  typed_value?: TypedKeyValue;
}

export interface Font {
  name: string;
  post_script_name: string;
  url?: string;
}

export interface GlobalGrading {
  enabled: boolean;
  params: Record<string, unknown>;
}
