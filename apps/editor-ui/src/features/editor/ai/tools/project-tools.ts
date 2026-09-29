import { tool, zodSchema } from "ai";
import { z } from "zod";
import { engineStore, selectPlayheadTime } from "@/features/editor/engine";
import { getProject } from "./resolve";

function summarizeProject() {
  const s = getProject();
  const clips = Object.values(s.clips);
  const tracks = Object.values(s.tracks);
  const durations = clips.map((c) => c.display.to);
  const durationMs = durations.length ? Math.max(...durations) : 0;

  return {
    projectName: s.name,
    durationMs,
    trackCount: tracks.length,
    clipCount: clips.length,
    uploadCount: s.uploads.length,
    folderCount: s.folders.length,
    selection: s.ui?.selection ?? [],
    playheadMs: selectPlayheadTime(s),
    tracks: tracks.map((t) => ({
      id: t.id,
      type: t.type,
      group: t.group,
      name: t.name,
      order: t.order,
      clipCount: t.clipIds.length,
    })),
    clips: clips.slice(0, 60).map((c) => ({
      id: c.id,
      name: c.name,
      type: c.type,
      startMs: c.display.from,
      endMs: c.display.to,
    })),
    folders: s.folders.map((f) => ({ id: f.id, name: f.name })),
  };
}

export function buildProjectTools() {
  return {
    get_project_summary: tool({
      description:
        "Return a structured summary of the current video project: tracks, a capped preview of clips (use search_clips for the rest), folders, uploads and the selected clip. Use this to understand the project before making changes.",
      inputSchema: zodSchema(z.object({})),
      execute: async () => summarizeProject(),
    }),

    get_media_assets: tool({
      description:
        "List all imported media assets (videos, images, audio) with metadata only — never the file bytes. Use folderId to group assets. Returns id, name, type, size, duration, width, height.",
      inputSchema: zodSchema(z.object({ folderId: z.string().optional() })),
			execute: async ({ folderId }) => {
				const s = getProject();
				const uploads = s.uploads
					.filter((u) => !folderId || u.folderId === folderId)
					.map((u) => ({
						id: u.id,
						name: u.fileName,
						type: u.type,
						size: u.fileSize,
						duration: u.duration ?? null,
						width: u.width ?? null,
						height: u.height ?? null,
						folderId: u.folderId ?? null,
						source: "uploads" as const,
					}));
				// Project-library rows live in a second inventory (`mediaAssets`:
				// native-ingested / downloaded assets). They used to be invisible
				// here AND unresolvable by add_to_timeline, so library-only media
				// could never reach the timeline through the agent.
				const library = (s.mediaAssets ?? []).map((a) => ({
					id: a.id,
					name: a.name,
					type: a.kind,
					size: null,
					duration: a.duration ?? null,
					width: a.width ?? null,
					height: a.height ?? null,
					folderId: null,
					source: "library" as const,
				}));
				return {
					uploads: [...uploads, ...library],
					folders: s.folders.map((f) => ({ id: f.id, name: f.name })),
				};
			},
    }),

    search_clips: tool({
      description:
        "Search timeline clips by free-text query, type filter (video/image/audio/text/caption), or track. Returns id, name, type, track, start/end ms. Use this when the clip you need may not appear in the project summary.",
      inputSchema: zodSchema(
        z.object({
          query: z.string().optional(),
          type: z.string().optional(),
          trackId: z.string().optional(),
        }),
      ),
      execute: async ({ query, type, trackId }) => {
        const s = getProject();
        const q = query?.toLowerCase();
        const hits = Object.values(s.clips)
          .filter((c) => (trackId ? c.trackId === trackId : true))
          .filter((c) => (type ? c.type === type : true))
          .filter((c) => (q ? (c.name ?? "").toLowerCase().includes(q) : true))
          .map((c) => ({
            id: c.id,
            name: c.name,
            type: c.type,
            trackId: c.trackId,
            startMs: c.display.from,
            endMs: c.display.to,
          }));
        return { ok: true, count: hits.length, clips: hits };
      },
    }),

    get_clip: tool({
      description:
        "Return full details for a single clip by id: track, display range, transform, effects and keyframe count. Use this to inspect a specific clip before editing it.",
      inputSchema: zodSchema(z.object({ clipId: z.string() })),
      execute: async ({ clipId }) => {
        const s = getProject();
        const c = s.clips[clipId];
        if (!c) return { ok: false, error: "Clip not found." };
        return {
          ok: true,
          id: c.id,
          name: c.name,
          type: c.type,
          trackId: c.trackId,
          display: c.display,
          trim: c.trim,
          transform: c.transform,
          effectIds: c.appliedEffects?.map((e) => ({ id: e.id, kind: e.kind })) ?? [],
          keyframeCount: c.keyframeIds?.length ?? 0,
        };
      },
    }),

    get_track: tool({
      description: "Return details for a single track by id or name (id, type, name, order, clip ids).",
      inputSchema: zodSchema(z.object({ trackId: z.string().optional(), name: z.string().optional() })),
      execute: async ({ trackId, name }) => {
        const s = getProject();
        const track = trackId
          ? s.tracks[trackId]
          : Object.values(s.tracks).find((t) => t.name?.toLowerCase() === name?.toLowerCase());
        if (!track) return { ok: false, error: "Track not found." };
        return {
          ok: true,
          id: track.id,
          name: track.name,
          type: track.type,
          order: track.order,
          clipIds: track.clipIds,
        };
      },
    }),
  };
}
