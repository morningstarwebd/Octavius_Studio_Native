/**
 * Minimal, deterministic interchange exporters generated from the live project.
 * Text formats only (CMX3600 EDL and FCPXML). No binary AAF/OMF is attempted.
 */

import type { Project } from "../engine/engine-core";
import { download } from "../../../utils/download";

function fpsOf(project: Project): number {
  const id = (project as any).rootSequenceId;
  return project.sequences?.[id]?.fps || 30;
}

function timecode(ms: number, fps: number): string {
  const totalFrames = Math.max(0, Math.round((ms / 1000) * fps));
  const frames = totalFrames % fps;
  const totalSeconds = Math.floor(totalFrames / fps);
  const s = totalSeconds % 60;
  const m = Math.floor(totalSeconds / 60) % 60;
  const h = Math.floor(totalSeconds / 3600);
  return [h, m, s, frames].map((n) => String(n).padStart(2, "0")).join(":");
}

function escapeXml(value: string): string {
  return value.replace(/[<>&"']/g, (c) => ({ "<": "&lt;", ">": "&gt;", "&": "&amp;", '"': "&quot;", "'": "&apos;" })[c] as string);
}

export function buildEdl(project: Project): string {
  const fps = fpsOf(project);
  const lines = ["TITLE: Octavius Studio", "FCM: NON-DROP FRAME", ""];
  const clips = Object.values(project.clips ?? {})
    .filter((c) => c.type === "video" || c.type === "audio")
    .sort((a, b) => a.display.from - b.display.from);
  clips.forEach((clip, i) => {
    const track = project.tracks[clip.trackId];
    const channel = clip.type === "audio" ? "A" : `V${track?.name?.replace(/^V/i, "") || "1"}`;
    // CMX3600 cut event: reel, channel, transition, source in/out, record in/out.
    lines.push(
      `${String(i + 1).padStart(3, "0")}  AX       ${channel.padEnd(5)} C        ` +
      `${timecode(clip.trim.from, fps)} ${timecode(clip.trim.to, fps)} ` +
      `${timecode(clip.display.from, fps)} ${timecode(clip.display.to, fps)}`,
    );
  });
  return `${lines.join("\n")}\n`;
}

export function buildFcpXml(project: Project): string {
  const fps = fpsOf(project);
  const clips = Object.values(project.clips ?? {})
    .filter((c) => c.type === "video" || c.type === "audio")
    .sort((a, b) => a.display.from - b.display.from);
  const frames = (ms: number) => Math.max(0, Math.round((ms / 1000) * fps));
  const duration = clips.reduce((max, c) => Math.max(max, frames(c.display.to)), 0);
  const assets = clips.map((clip, i) =>
    `    <asset id="asset-${i}" name="${escapeXml(clip.name)}" src="${escapeXml(String(clip.details?.src ?? clip.name))}" duration="${frames(clip.trim.to)}/${fps}s"/>`,
  ).join("\n");
  const items = clips.map((clip, i) =>
    `        <clipitem id="clipitem-${i}" name="${escapeXml(clip.name)}"><asset id="asset-${i}"/>` +
    `<start>${frames(clip.display.from)}</start><end>${frames(clip.display.to)}</end>` +
    `<in>${frames(clip.trim.from)}</in><out>${frames(clip.trim.to)}</out></clipitem>`,
  ).join("\n");
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<fcpxml version="1.8">',
    '  <resources>',
    `    <format id="fmt1" width="${(project.sequences as any)?.[(project as any).rootSequenceId]?.canvas?.width || 1920}" height="${(project.sequences as any)?.[(project as any).rootSequenceId]?.canvas?.height || 1080}" frameDuration="1/${fps}s"/>`,
    '    <!-- FCPXML asset resources -->',
    assets,
    '  </resources>',
    '  <library>',
    `    <event name="Octavius Studio" uid="octavius-event">`,
    `      <project name="${escapeXml(project.name || "Untitled")}">`,
    `        <sequence name="Main" duration="${duration}/${fps}s" format="fmt1">`,
    "          <spine>",
    items,
    "          </spine>",
    "        </sequence>",
    "      </project>",
    "    </event>",
    "  </library>",
    "</fcpxml>",
    "",
  ].join("\n");
}

export function downloadInterchange(content: string, filename: string, mime: string): void {
  const url = URL.createObjectURL(new Blob([content], { type: mime }));
  download(url, filename);
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
