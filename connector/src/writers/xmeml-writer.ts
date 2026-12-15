/**
 * connector/src/writers/xmeml-writer.ts
 *
 * FCP7 XML (xmeml) v5 writer — the single interchange file that imports into
 * BOTH Premiere Pro and DaVinci Resolve.
 *
 * Consumes TransferPlan (not raw snapshot) so baked vs native vs translated
 * decisions are already resolved. In V1, baked clips are emitted as normal
 * clipitems whose file points at baked/R-XXX.mov.
 */

import type { ExportSnapshot } from "../types/snapshot.js";
import type { TransferPlan } from "../types/transfer-plan.js";
import { escapeXml } from "../utils/xml.js";
import { msToFrames, xmemlTimebase, isNtscFps } from "../utils/time.js";
import { buildMediaMap } from "../package/media-map.js";

export interface XmemlOptions {
  /** Directory name that will hold the package's media folder (for pathurl). */
  mediaDir?: string;
  bakedDir?: string;
}

export function buildXmeml(
  snapshot: ExportSnapshot,
  plan: TransferPlan,
  opts: XmemlOptions = {},
): string {
  const mediaDir = opts.mediaDir ?? "media";
  const bakedDir = opts.bakedDir ?? "baked";
  const fps = snapshot.fps;
  const tb = xmemlTimebase(fps);
  const ntsc = isNtscFps(fps) ? "TRUE" : "FALSE";
  const totalFrames = msToFrames(snapshot.durationMs, fps);
  const mediaMap = buildMediaMap(snapshot);

  // Maps: clipId -> TransferDecision
  const decisionById = new Map(plan.objects.map((d) => [d.objectId, d] as const));
  const isBaked = (id: string) => decisionById.get(id)?.transfer === "BAKE";
  const isManual = (id: string) => decisionById.get(id)?.transfer === "MANUAL";

  // Baked file lookup: bakeGroupId -> file path
  const bakeGroupById = new Map(plan.bakeGroups.map((g) => [g.id, g] as const));
  const bakedFileForClip = (clipId: string): string | undefined => {
    const d = decisionById.get(clipId);
    if (!d?.bakeGroupId) return undefined;
    const g = bakeGroupById.get(d.bakeGroupId);
    if (!g) return undefined;
    return `${bakedDir}/${g.id}.mov`;
  };

  // Dedup helper removed in favor of inlined file generation (see below).
  // Kept fileId counter only for diagnostics; files are now inlined per clipitem
  // with stable sanitized ids for Premiere/Resolve compatibility.

  // ── Collect tracks, sorted by order ───────────────────────────────
  const orderedTracks = [...snapshot.tracks].sort((a, b) => a.order - b.order);

  // Map trackId -> clips sorted by display.from
  const clipsByTrack = new Map<string, ExportSnapshot["clips"][number][]>();
  for (const t of orderedTracks) clipsByTrack.set(t.id, []);
  for (const c of snapshot.clips) {
    const arr = clipsByTrack.get(c.trackId);
    if (arr) arr.push(c);
    else {
      // Clip on a deleted/hidden track — put on first video track as fallback
      const fallback = orderedTracks.find((t) => t.group === "video") ?? orderedTracks[0];
      if (fallback) clipsByTrack.get(fallback.id)?.push(c);
    }
  }
  for (const arr of clipsByTrack.values()) arr.sort((a, b) => a.display.from - b.display.from);

  // Split tracks into video + audio xmeml groups
  type XTrack = { id: string; name: string; clips: ExportSnapshot["clips"][number][] };
  const videoXTracks: XTrack[] = [];
  const audioXTracks: XTrack[] = [];
  for (const t of orderedTracks) {
    const clips = clipsByTrack.get(t.id) ?? [];
    // No clips -> still emit empty track so track structure is preserved
    const xTrack: XTrack = { id: t.id, name: t.name, clips };
    if (t.group === "audio") audioXTracks.push(xTrack);
    else videoXTracks.push(xTrack); // video, text, subtitle, overlay all -> video in xmeml
  }

  // ── Transitions (only translatable BETWEEN ones become transitionitems) ─
  const translatableTransitions = snapshot.transitions.filter((tr) => {
    const d = decisionById.get(tr.id);
    return d?.transfer === "TRANSLATE";
  });

  // ── Inlined file + clipitem helpers (M1 hard gate: correct ports) ──
  function buildClipitemXmlInlined(clip: ExportSnapshot["clips"][number]): string {
    const decision = decisionById.get(clip.id);
    const bakedPath = isBaked(clip.id) ? bakedFileForClip(clip.id) : undefined;
    const startF = msToFrames(clip.display.from, fps);
    const endF = msToFrames(clip.display.to, fps);
    const durationF = Math.max(1, endF - startF);
    const inF = bakedPath ? 0 : msToFrames(clip.trim.from, fps);
    const srcOutF = bakedPath ? durationF : msToFrames(clip.trim.to, fps);
    const isAudioClip = clip.type === "audio";
    const mediaType = isAudioClip ? "audio" : "video";
    let fileId: string;
    let baseName: string;
    let packagePath: string;
    if (bakedPath) {
      fileId = `file-baked-${clip.id}`;
      baseName = bakedPath.split("/").pop()!;
      packagePath = bakedPath;
    } else {
      const entry = mediaMap.byClipId.get(clip.id);
      if (entry) {
        fileId = `file-${sanitize(entry.filename)}-${clip.id.slice(0, 6)}`;
        baseName = entry.filename;
        packagePath = mediaDir !== "media" ? entry.packagePath.replace(/^media\//, `${mediaDir}/`) : entry.packagePath;
      } else {
        fileId = `file-${sanitize(clip.name)}-${clip.id.slice(0, 6)}`;
        baseName = clip.name;
        packagePath = `${mediaDir}/${sanitize(baseName)}`;
      }
    }
    // File duration: baked = timeline duration, source = full file duration
    // For source clips: prefer sourceDuration if present, else estimate as at least trim.to
    // and ensure >= out so import never truncates.
    const rawSrcDurationMs = clip.sourceDuration ? clip.sourceDuration * 1000 : clip.trim.to;
    const estFileDurationMs = Math.max(rawSrcDurationMs, clip.trim.to);
    const srcDurationMs = bakedPath ? clip.display.to - clip.display.from : estFileDurationMs;
    const totalFileFrames = bakedPath ? durationF : Math.max(msToFrames(srcDurationMs, fps), srcOutF);
    const fileXmlBody = buildFileElement(fileId, baseName, packagePath, fps, totalFileFrames, snapshot);
    let filterXml = "";
    if (!bakedPath && decision && decision.transfer !== "MANUAL") filterXml = buildFilterXml(clip, snapshot, fps);
    // A/V sync links — emit correct trackindex namespace: video tracks 1..V, audio tracks 1..A
    let linkXml = "";
    const linkGroupId = (clip as unknown as Record<string, unknown>)["linkGroupId"] as string | undefined;
    if (linkGroupId && (clip.type === "video" || clip.type === "image")) {
      const peers = snapshot.clips.filter(
        (c) => c.id !== clip.id && (c as unknown as Record<string, unknown>)["linkGroupId"] === linkGroupId,
      );
      if (peers.length > 0) {
        const videoOrder = orderedTracks.filter((t) => t.group !== "audio");
        const audioOrder = orderedTracks.filter((t) => t.group === "audio");
        const links = peers
          .map((peer) => {
            const isPeerVideo = peer.type !== "audio";
            const order = isPeerVideo ? videoOrder : audioOrder;
            const peerTrackIdx = order.findIndex((t) => t.id === peer.trackId);
            const peerTrackClips = clipsByTrack.get(peer.trackId) ?? [];
            const peerClipIdx = peerTrackClips.findIndex((c) => c.id === peer.id);
            const mt = isPeerVideo ? "video" : "audio";
            // FCP7: trackindex is 1-based within its media type (video vs audio)
            return `<link><linkclipref>${escapeXml(peer.id)}</linkclipref><mediatype>${mt}</mediatype><trackindex>${peerTrackIdx + 1}</trackindex><clipindex>${peerClipIdx + 1}</clipindex></link>`;
          })
          .join("");
        linkXml = links;
      }
    }
    return `<clipitem id="${escapeXml(clip.id)}"><name>${escapeXml(clip.name || clip.id)}</name><duration>${durationF}</duration><rate><timebase>${tb}</timebase><ntsc>${ntsc}</ntsc></rate><start>${startF}</start><end>${endF}</end><in>${inF}</in><out>${srcOutF}</out>${fileXmlBody}<sourcetrack><mediatype>${mediaType}</mediatype><trackindex>1</trackindex></sourcetrack>${filterXml}${linkXml}<enabled>TRUE</enabled></clipitem>`;
  }

  function buildTrackXmlInlined(track: XTrack): string {
    const clipitems = track.clips
      .map((clip) => {
        const manual = isManual(clip.id);
        const xml = buildClipitemXmlInlined(clip);
        return manual ? `<!-- MANUAL:${escapeXml(decisionById.get(clip.id)?.reason ?? "")} -->${xml}` : xml;
      })
      .join("");
    const transForTrack = translatableTransitions.filter((tr) => {
      const out = snapshot.clips.find((c) => c.id === tr.outgoingClipId);
      return out?.trackId === track.id;
    });
    const transXml = transForTrack
      .map((tr) => {
        const outClip = snapshot.clips.find((c) => c.id === tr.outgoingClipId);
        if (!outClip) return "";
        const cutF = msToFrames(outClip.display.to, fps);
        const durF = msToFrames(tr.durationMs, fps);
        let startF: number, endF: number;
        if (tr.alignment === "start") { startF = cutF; endF = cutF + durF; }
        else if (tr.alignment === "end") { startF = cutF - durF; endF = cutF; }
        else { const half = Math.round(durF / 2); startF = cutF - half; endF = cutF + half; }
        return `<transitionitem><start>${startF}</start><end>${endF}</end><alignment>${escapeXml(tr.alignment)}</alignment><effect><name>Cross Dissolve</name><effectid>Cross Dissolve</effectid><effectcategory>dissolve</effectcategory><rate><timebase>${tb}</timebase><ntsc>${ntsc}</ntsc></rate></effect></transitionitem>`;
      })
      .join("");
    return `<track>${clipitems}${transXml}<enabled>TRUE</enabled><locked>FALSE</locked></track>`;
  }

  const videoTracksInlined = videoXTracks.map(buildTrackXmlInlined).join("");
  const audioTracksInlined = audioXTracks.map(buildTrackXmlInlined).join("");

  const sequenceDuration = String(totalFrames);
  const seqName = escapeXml(snapshot.name || "Sequence 1");

  const formatXml = (() => {
    const w = snapshot.width;
    const h = snapshot.height;
    // D9: declare the sequence PAR; square stays the historical literal.
    const pa = snapshot.pixelAspect;
    const par =
      pa && Number.isInteger(pa.num) && Number.isInteger(pa.den) && pa.num > 0 && pa.den > 0 && pa.num !== pa.den
        ? `${pa.num}:${pa.den}`
        : "square";
    const anamorphic = par === "square" ? "FALSE" : "TRUE";
    return `<format><samplecharacteristics><rate><timebase>${tb}</timebase><ntsc>${ntsc}</ntsc></rate><width>${w}</width><height>${h}</height><anamorphic>${anamorphic}</anamorphic><pixelaspectratio>${par}</pixelaspectratio><fielddominance>none</fielddominance><colordepth>24</colordepth></samplecharacteristics></format>`;
  })();

  const mediaXml = `<media><video>${formatXml}${videoTracksInlined}</video><audio>${formatXml}${audioTracksInlined}</audio></media>`;

  const sequenceXml = `<sequence id="${escapeXml(snapshot.id)}"><name>${seqName}</name><duration>${sequenceDuration}</duration><rate><timebase>${tb}</timebase><ntsc>${ntsc}</ntsc></rate>${mediaXml}</sequence>`;

  const xml = `<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE xmeml>\n<xmeml version="5">${sequenceXml}</xmeml>`;
  return xml;
}

function buildFileElement(
  fileId: string,
  baseName: string,
  packagePath: string,
  fps: number,
  durationFrames: number,
  snapshot?: ExportSnapshot,
): string {
  const tb = xmemlTimebase(fps);
  const ntsc = isNtscFps(fps) ? "TRUE" : "FALSE";
  const w = snapshot?.width ?? 1920;
  const h = snapshot?.height ?? 1080;
  // file://localhost absolute URL with package-relative name — Premiere/Resolve
  // will prompt to relink via filename if path doesn't exist; the actual unzip
  // location is the same folder as the xml.
  const pathurl = `file://localhost/${escapeXml(packagePath)}`;
  return `<file id="${escapeXml(fileId)}"><name>${escapeXml(baseName)}</name><pathurl>${pathurl}</pathurl><rate><timebase>${tb}</timebase><ntsc>${ntsc}</ntsc></rate><duration>${durationFrames}</duration><media><video><samplecharacteristics><rate><timebase>${tb}</timebase><ntsc>${ntsc}</ntsc></rate><width>${w}</width><height>${h}</height></samplecharacteristics></video></media></file>`;
}

function buildFilterXml(
  clip: ExportSnapshot["clips"][number],
  snapshot: ExportSnapshot,
  fps: number,
): string {
  const parts: string[] = [];
  const t = clip.transform;

  const effScaleX = t.flipX ? -t.scaleX : t.scaleX;
  const effScaleY = t.flipY ? -t.scaleY : t.scaleY;
  const hasMotion =
    t.x !== 0 || t.y !== 0 || effScaleX !== 1 || effScaleY !== 1 || t.rotate !== 0;

  const canvasW = snapshot.width || 1920;
  const canvasH = snapshot.height || 1080;
  const cx = canvasW / 2 + t.x;
  const cy = canvasH / 2 + t.y;

  if (hasMotion) {
    const scalePct = Math.round(((effScaleX + effScaleY) / 2) * 100);
    // Premiere expects Center as "x, y" string, Scale as percent, Rotation degrees.
    const centerParam = `<parameter><name>Center</name><value>${cx}, ${cy}</value></parameter>`;
    const scaleParam = `<parameter><name>Scale</name><value>${scalePct}</value></parameter>`;
    // Non-uniform scale or flip via separate params — emit if needed.
    const scaleXParam = effScaleX !== effScaleY ? `<parameter><name>Scale X</name><value>${Math.round(effScaleX * 100)}</value></parameter>` : "";
    const scaleYParam = effScaleX !== effScaleY ? `<parameter><name>Scale Y</name><value>${Math.round(effScaleY * 100)}</value></parameter>` : "";
    const rotationParam = `<parameter><name>Rotation</name><value>${t.rotate}</value></parameter>`;
    const anchorParam = `<parameter><name>Anchor Point</name><value>${t.anchorX}, ${t.anchorY}</value></parameter>`;
    parts.push(
      `<filter><effect><name>Motion</name><effectid>motion</effectid><effectcategory>motion</effectcategory><parameter><name>dummy</name><value>0</value></parameter>${centerParam}${scaleParam}${scaleXParam}${scaleYParam}${rotationParam}${anchorParam}</effect></filter>`,
    );
  }

  if (t.opacity !== 1) {
    const pct = Math.round(t.opacity * 100);
    parts.push(
      `<filter><effect><name>Opacity</name><effectid>opacity</effectid><effectcategory>video</effectcategory><parameter><name>Opacity</name><value>${pct}</value></parameter></effect></filter>`,
    );
  }

  // Effect filters → named xmeml effects where translatable
  for (const eff of clip.appliedEffects.filter((e) => e.enabled)) {
    const fx = effectToFilterXml(eff, fps);
    if (fx) parts.push(fx);
  }

  // Keyframes are NOT emitted in V1: no keyframe XML is written here. Static
  // opacity/volume filters carry a single value only. Full keyframe fidelity
  // is deferred to V1.1; the classifier warns about bezier linearization and
  // time-remap clips are routed to manual/bake.
  return parts.join("");
}

function effectToFilterXml(
  eff: { id: string; kind: string; params: Record<string, unknown>; enabled: boolean },
  _fps: number,
): string | null {
  switch (eff.kind) {
    case "brightness":
    case "brightness-contrast": {
      const b = (eff.params["brightness"] as number | undefined) ?? 0;
      const c = (eff.params["contrast"] as number | undefined) ?? 0;
      return `<filter><effect><name>Brightness &amp; Contrast</name><effectid>Brightness &amp; Contrast</effectid><effectcategory>color</effectcategory><parameter><name>Brightness</name><value>${b}</value></parameter><parameter><name>Contrast</name><value>${c}</value></parameter></effect></filter>`;
    }
    case "contrast": {
      const c = (eff.params["contrast"] as number | undefined) ?? 0;
      return `<filter><effect><name>Brightness &amp; Contrast</name><effectid>Brightness &amp; Contrast</effectid><effectcategory>color</effectcategory><parameter><name>Contrast</name><value>${c}</value></parameter></effect></filter>`;
    }
    case "saturation": {
      const s = (eff.params["saturation"] as number | undefined) ?? 100;
      return `<filter><effect><name>Saturation</name><effectid>saturation</effectid><effectcategory>color</effectcategory><parameter><name>Saturation</name><value>${s}</value></parameter></effect></filter>`;
    }
    case "blur":
    case "gaussian-blur": {
      const r = (eff.params["radius"] as number | undefined) ?? (eff.params["amount"] as number | undefined) ?? 5;
      return `<filter><effect><name>Gaussian Blur</name><effectid>Gaussian Blur</effectid><effectcategory>blur</effectcategory><parameter><name>Radius</name><value>${r}</value></parameter></effect></filter>`;
    }
    default:
      return null; // caller ensures only translatable effects reach here
  }
}

function sanitize(name: string): string {
  return name.replace(/[^a-zA-Z0-9._-]/g, "_").slice(0, 120) || "media";
}
