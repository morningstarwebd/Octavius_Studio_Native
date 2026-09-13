/**
 * connector/src/package/media-map.ts
 *
 * Sole source of truth for media packaging paths.
 * Every file is always `media/<hash8>_<sanitized basename>` — SHA-256 is
 * the canonical identity; packagePath is the physical representation.
 */
import { sanitizeFilename, hashPrefix } from "./media-naming.js";
const SYNTHETIC_TYPES = new Set(["text", "caption", "motion-graphic", "shape", "colormatte"]);
export function buildMediaMap(snapshot) {
    const byMediaId = new Map();
    const byClipId = new Map();
    for (const clip of snapshot.clips) {
        if (SYNTHETIC_TYPES.has(clip.type))
            continue;
        const info = extractMediaInfo(clip.details, clip);
        const mediaId = info.mediaId ?? `clip:${clip.id}`;
        const filename = info.filename ?? clip.name;
        // Always hash-prefixed, never bare basename
        const packagePath = `media/${hashPrefix(mediaId)}_${sanitizeFilename(filename)}`;
        let entry = byMediaId.get(mediaId);
        if (!entry) {
            entry = { mediaId, filename, packagePath, probe: info.probe, clipIds: [] };
            byMediaId.set(mediaId, entry);
        }
        entry.clipIds.push(clip.id);
        byClipId.set(clip.id, entry);
    }
    return { byMediaId, byClipId, list: [...byMediaId.values()] };
}
function extractMediaInfo(details, clip) {
    const candidates = [
        details["assetRef"],
        details["mediaId"],
        details["media_id"],
        details["hash"],
        details["src"],
        details["fileName"],
        details["filename"],
    ];
    let mediaId;
    let filename;
    for (const c of candidates) {
        if (typeof c !== "string")
            continue;
        if (c.startsWith("runtime://sha256:")) {
            mediaId = c.replace("runtime://", "");
            const fn = (details["fileName"] ?? details["filename"] ?? details["originalName"]);
            filename = fn ?? clip.name;
            break;
        }
        if (c.startsWith("sha256:")) {
            mediaId = c;
            // allow filename to be resolved from fileName/originalName if present
            const fn = (details["fileName"] ?? details["filename"] ?? details["originalName"]);
            if (fn)
                filename = fn;
            break;
        }
    }
    if (!filename) {
        const fn = (details["fileName"] ?? details["filename"] ?? details["originalName"] ?? details["src"]);
        if (typeof fn === "string") {
            const last = fn.split("/").pop() ?? fn;
            filename = last.split("?")[0].split("#")[0] || clip.name;
            if (filename.startsWith("blob:"))
                filename = clip.name;
        }
        else {
            filename = clip.name;
        }
    }
    const probe = (details["probe"] ?? details["mediaProbe"]);
    return { mediaId, filename, probe };
}
