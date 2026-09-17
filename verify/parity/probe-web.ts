// Web-side media probe: runs the SAME file the native probe reads through the
// web editor's real MediaInfo provider (mediainfo.js) + canonical mapper, so
// the two can be compared field-for-field.
//
// Run from apps/editor-ui (needs its node_modules):
//   PARITY_DIR=... ./node_modules/.bin/tsx ../../verify/parity/probe-web.ts

import fs from "node:fs";
import path from "node:path";

async function main() {
  const dir = process.env.PARITY_DIR ?? process.cwd();
  const file = path.join(dir, "media", "clip.mp4");
  if (!fs.existsSync(file)) {
    console.log("SKIP probe-web: media/clip.mp4 missing (generate it with ffmpeg)");
    return;
  }

  // mediainfo.js must be resolved from apps/editor-ui/node_modules — this
  // script lives outside that tree, so a bare specifier fails to resolve.
  const MI_ROOT =
    process.env.EDITOR_UI_MODULES ??
    "D:\\Octavius_Studio_Native\\apps\\editor-ui\\node_modules\\mediainfo.js\\dist";
  const { default: MediaInfoFactory } = await import(
    `file:///${MI_ROOT.replace(/\\/g, "/")}/esm/index.js`
  );
  const { mapMediaInfoResult } = await import(
    "../../apps/editor-ui/src/features/editor/media/probe/media-info-mapper"
  );

  const buf = fs.readFileSync(file);
  const mi = await MediaInfoFactory({
    format: "object",
    locateFile: (f: string) =>
      path.join(process.cwd(), "node_modules", "mediainfo.js", "dist", f),
  });

  const info = await mi.analyzeData(
    () => buf.length,
    (chunkSize: number, offset: number) =>
      new Uint8Array(buf.subarray(offset, offset + chunkSize)),
  );
  mi.close();

  // Raw MediaInfo `Duration` — needed to tell a mapper bug from a unit
  // mismatch (MediaInfo seconds vs the mapper's ms contract).
  const general = (info as any)?.media?.track?.find((t: any) => t["@type"] === "General");
  console.log("raw MediaInfo Duration:", general?.Duration);

  const mapped = mapMediaInfoResult(info as any);
  fs.writeFileSync(path.join(dir, "probe-web.json"), JSON.stringify(mapped, null, 2));
  console.log("web probe:", JSON.stringify(mapped));
}

main().catch((e) => {
  console.error("probe-web FAILED:", e?.message ?? e);
  process.exit(1);
});
