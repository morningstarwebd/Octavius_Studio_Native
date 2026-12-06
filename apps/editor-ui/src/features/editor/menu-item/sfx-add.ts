/**
 * SFX add-to-timeline (U2). Previously `handleAddAudio` dispatched to a
 * console.log-only stub: clicking a sound effect did nothing at all.
 * This mirrors the working music panel (`audios.tsx`): build the upload
 * row for the remote SFX source and place it via the shared
 * `addFileToTimeline` ingest — but, unlike the sibling, the result is
 * honored: success is reported only when placement confirms, and every
 * failure path names the reason.
 */

import type { UploadedFile } from "@/store/upload-store";

export interface SfxAddDeps {
	addToTimeline: (upload: UploadedFile) => Promise<{ success: boolean; error: string | null }>;
	probeDuration: (src: string) => Promise<number | undefined>;
	newId?: () => string;
	now?: () => number;
}

export interface SfxPayload {
	name?: string;
	details?: Record<string, unknown>;
	metadata?: Record<string, unknown>;
}

export type SfxAddResult =
	| { ok: true; name: string }
	| { ok: false; error: string };

export async function addSoundEffect(
	payload: SfxPayload,
	deps: SfxAddDeps,
): Promise<SfxAddResult> {
	const name = typeof payload.name === "string" && payload.name ? payload.name : "Sound effect";
	const src =
		typeof payload.details?.src === "string" ? (payload.details.src as string) : "";
	if (!src) {
		return { ok: false, error: `"${name}" has no audio source to add` };
	}
	const metaDuration = payload.metadata?.duration;
	const probed =
		typeof metaDuration === "number" && Number.isFinite(metaDuration) && metaDuration > 0
			? metaDuration
			: await deps.probeDuration(src);
	let report: { success: boolean; error: string | null };
	try {
		report = await deps.addToTimeline({
			id: deps.newId?.() ?? Math.random().toString(36).substring(2, 15),
			fileName: name,
			filePath: src,
			fileSize: 0,
			contentType: "audio/mp3",
			type: "audio",
			objectUrl: src,
			status: "completed",
			progress: 100,
			createdAt: deps.now?.() ?? Date.now(),
			duration: probed ?? 10,
		});
	} catch (error) {
		return {
			ok: false,
			error: error instanceof Error ? error.message : String(error),
		};
	}
	if (!report.success) {
		return { ok: false, error: report.error ?? "timeline placement failed" };
	}
	return { ok: true, name };
}

/** Real duration probe for a remote audio URL (metadata only). */
export function probeAudioDuration(src: string): Promise<number | undefined> {
	return new Promise((resolve) => {
		try {
			const audio = new Audio();
			audio.preload = "metadata";
			audio.onloadedmetadata = () => {
				resolve(
					Number.isFinite(audio.duration) && audio.duration > 0
						? audio.duration
						: undefined,
				);
			};
			audio.onerror = () => resolve(undefined);
			audio.src = src;
		} catch {
			resolve(undefined);
		}
	});
}

/** Production wiring: real timeline ingest + real duration probe. */
export async function addEditorSoundEffect(payload: SfxPayload): Promise<SfxAddResult> {
	const { addFileToTimeline } = await import("@/store/upload-store");
	return addSoundEffect(payload, {
		addToTimeline: (upload) => addFileToTimeline(upload),
		probeDuration: probeAudioDuration,
	});
}
