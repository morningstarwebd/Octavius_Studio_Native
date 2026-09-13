"use client";

/**
 * Bridge that lets an in-browser agent tool request files from the user.
 * The agent runs in the browser; it cannot silently read the user's filesystem.
 * The AI panel registers a real <input type=file> picker here, so `import_media`
 * awaits a genuine user selection instead of accessing arbitrary paths.
 */

export interface FilePickerOptions {
  directory?: boolean;
  accept?: string;
}

type FilePickerImpl = (opts: FilePickerOptions) => Promise<File[]>;

let impl: FilePickerImpl | null = null;

export function setFilePicker(fn: FilePickerImpl | null): void {
  impl = fn;
}

export function pickFiles(opts: FilePickerOptions = {}): Promise<File[]> {
  if (!impl) return Promise.resolve([]);
  return impl(opts);
}
