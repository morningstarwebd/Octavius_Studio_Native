import type {
  HandshakeRequest,
  HandshakeResponse,
  ExportSubmit,
  ExportAccepted,
  ExportRejected,
  ExportProgress,
  ExportCompleted,
  ExportFailed,
  ExportCancel,
  ExportSnapshot,
  ExportSettings,
  Capability,
} from './protocol/types';

const PROTOCOL_VERSION = '1.0';
const SCHEMA_VERSION = 1;
const RUNTIME_URL = 'ws://127.0.0.1:9876';

export async function isRuntimeAvailable(timeoutMs = 2000): Promise<boolean> {
  try {
    const ws = new WebSocket(RUNTIME_URL);
    return await new Promise<boolean>((resolve) => {
      const timer = setTimeout(() => {
        ws.close();
        resolve(false);
      }, timeoutMs);
      ws.onopen = () => {
        clearTimeout(timer);
        ws.close();
        resolve(true);
      };
      ws.onerror = () => {
        clearTimeout(timer);
        resolve(false);
      };
    });
  } catch {
    return false;
  }
}

type ProgressCallback = (progress: ExportProgress) => void;
type CompletionCallback = (result: ExportCompleted) => void;
type FailureCallback = (error: ExportFailed) => void;

export class RuntimeClient {
  private ws: WebSocket;
  private progressCallback?: ProgressCallback;
  private completionCallbacks: Map<string, CompletionCallback> = new Map();
  private failureCallbacks: Map<string, FailureCallback> = new Map();
  private handshakeResolve?: (response: HandshakeResponse) => void;
  private connected = false;

  private constructor(ws: WebSocket) {
    this.ws = ws;
    this.ws.onmessage = (event) => this.handleMessage(event.data);
    this.ws.onclose = () => { this.connected = false; };
    this.ws.onerror = () => { this.connected = false; };
  }

  static async connect(url = RUNTIME_URL): Promise<RuntimeClient> {
    return new Promise<RuntimeClient>((resolve, reject) => {
      const ws = new WebSocket(url);
      const timer = setTimeout(() => {
        ws.close();
        reject(new Error('Connection timeout'));
      }, 5000);
      ws.onopen = () => {
        clearTimeout(timer);
        const client = new RuntimeClient(ws);
        client.connected = true;
        resolve(client);
      };
      ws.onerror = () => {
        clearTimeout(timer);
        reject(new Error('Failed to connect to native runtime'));
      };
    });
  }

  get isConnected(): boolean {
    return this.connected && this.ws.readyState === WebSocket.OPEN;
  }

  async handshake(options: {
    clientId: string;
    editorVersion: string;
    requiredCapabilities?: Capability[];
    preferredCapabilities?: Capability[];
  }): Promise<HandshakeResponse> {
    const request: HandshakeRequest = {
      type: 'handshake.request',
      protocol_version: PROTOCOL_VERSION,
      client_id: options.clientId,
      editor_version: options.editorVersion,
      schema_versions: [SCHEMA_VERSION],
      latest_schema_version: SCHEMA_VERSION,
      required_capabilities: options.requiredCapabilities ?? ['export.submit', 'export.cancel'],
      preferred_capabilities: options.preferredCapabilities ?? ['gpu.acceleration', 'hw.encoding'],
    };

    return new Promise<HandshakeResponse>((resolve, reject) => {
      this.handshakeResolve = resolve;
      this.ws.send(JSON.stringify(request));
      setTimeout(() => {
        if (this.handshakeResolve === resolve) {
          this.handshakeResolve = undefined;
          reject(new Error('Handshake timeout'));
        }
      }, 5000);
    });
  }

  async submitExport(options: {
    jobId: string;
    snapshot: ExportSnapshot;
    settings: ExportSettings;
    outputPath: string;
    onProgress?: ProgressCallback;
    onComplete?: CompletionCallback;
    onFailed?: FailureCallback;
  }): Promise<void> {
    const submit: ExportSubmit = {
      type: 'export.submit',
      job_id: options.jobId,
      schema_version: SCHEMA_VERSION,
      project_snapshot: options.snapshot,
      export_settings: options.settings,
      output_path: options.outputPath,
    };

    if (options.onProgress) this.progressCallback = options.onProgress;
    if (options.onComplete) this.completionCallbacks.set(options.jobId, options.onComplete);
    if (options.onFailed) this.failureCallbacks.set(options.jobId, options.onFailed);

    this.ws.send(JSON.stringify(submit));
  }

  async cancelExport(jobId: string): Promise<void> {
    const cancel: ExportCancel = {
      type: 'export.cancel',
      job_id: jobId,
    };
    this.ws.send(JSON.stringify(cancel));
    this.completionCallbacks.delete(jobId);
    this.failureCallbacks.delete(jobId);
  }

  close(): void {
    this.connected = false;
    this.ws.close();
  }

  private handleMessage(data: string): void {
    try {
      const msg = JSON.parse(data);
      switch (msg.type) {
        case 'handshake.response':
          this.handshakeResolve?.(msg as HandshakeResponse);
          this.handshakeResolve = undefined;
          break;
        case 'export.progress':
          this.progressCallback?.(msg as ExportProgress);
          break;
        case 'export.completed': {
          const completed = msg as ExportCompleted;
          this.completionCallbacks.get(completed.job_id)?.(completed);
          this.completionCallbacks.delete(completed.job_id);
          this.failureCallbacks.delete(completed.job_id);
          break;
        }
        case 'export.failed': {
          const failed = msg as ExportFailed;
          this.failureCallbacks.get(failed.job_id)?.(failed);
          this.failureCallbacks.delete(failed.job_id);
          this.completionCallbacks.delete(failed.job_id);
          break;
        }
        case 'export.accepted':
        case 'export.rejected':
          // Handled by caller via callbacks
          break;
      }
    } catch (e) {
      console.error('Failed to parse runtime message:', e);
    }
  }
}
