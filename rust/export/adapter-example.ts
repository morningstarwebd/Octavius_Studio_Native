/**
 * Native Export Adapter — Example Integration
 *
 * This file shows how to integrate the native export runtime
 * with the video editor's existing export flow.
 *
 * Place this file in: video-editor/src/features/editor/render/native-export-adapter.ts
 *
 * Then modify use-download-state.ts to call tryNativeExport() before
 * falling back to the browser export.
 */

const RUNTIME_URL = 'ws://127.0.0.1:9876';
const PROTOCOL_VERSION = '1.0';
const SCHEMA_VERSION = 1;

interface ExportSnapshot {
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
  background: { type: string; value: string };
  tracks: any[];
  clips: any[];
  transitions: any[];
  keyframes_by_clip: Record<string, Record<string, any>>;
  fonts: any[];
  global_grading: { enabled: boolean; params: Record<string, unknown> };
}

interface NativeExportResult {
  outputPath: string;
  durationMs: number;
}

interface NativeExportProgress {
  phase: string;
  percent: number;
  frameIndex: number;
  totalFrames: number;
  message: string;
}

export async function isRuntimeAvailable(timeoutMs = 2000): Promise<boolean> {
  try {
    const ws = new WebSocket(RUNTIME_URL);
    return await new Promise<boolean>((resolve) => {
      const timer = setTimeout(() => { ws.close(); resolve(false); }, timeoutMs);
      ws.onopen = () => { clearTimeout(timer); ws.close(); resolve(true); };
      ws.onerror = () => { clearTimeout(timer); resolve(false); };
    });
  } catch {
    return false;
  }
}

export async function tryNativeExport(
  snapshot: ExportSnapshot,
  onProgress?: (progress: NativeExportProgress) => void,
): Promise<NativeExportResult | null> {
  const available = await isRuntimeAvailable();
  if (!available) return null;

  const ws = new WebSocket(RUNTIME_URL);
  await new Promise<void>((resolve, reject) => {
    ws.onopen = () => resolve();
    ws.onerror = () => reject(new Error('Failed to connect'));
  });

  return new Promise<NativeExportResult>((resolve, reject) => {
    const jobId = crypto.randomUUID();

    ws.onmessage = (event) => {
      const msg = JSON.parse(event.data);
      if (msg.type === 'hello_ok') {
        if (msg.status !== 'ok') {
          ws.close();
          reject(new Error(msg.message || 'Handshake failed'));
          return;
        }
        // Submit export after handshake
        ws.send(JSON.stringify({
          type: 'export.submit',
          job_id: jobId,
          schema_version: SCHEMA_VERSION,
          project_snapshot: snapshot,
          export_settings: {
            width: snapshot.width,
            height: snapshot.height,
            fps: Math.round(snapshot.fps),
            codec: 'h264',
            container: 'mp4',
            quality: 'high',
            color_range: 'full',
          },
          output_path: `/tmp/export/${jobId}.mp4`,
        }));
      }
    };

    // Start handshake
    ws.send(JSON.stringify({
      type: 'hello',
      protocol_version: PROTOCOL_VERSION,
      client_id: crypto.randomUUID(),
      editor_version: '0.1.0',
      schema_versions: [SCHEMA_VERSION],
      latest_schema_version: SCHEMA_VERSION,
      required_capabilities: ['export.submit', 'export.cancel'],
      preferred_capabilities: ['gpu.acceleration', 'hw.encoding'],
    }));
  });
}
