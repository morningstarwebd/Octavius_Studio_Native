// Web reference runner: replays verify/parity/sequence.json through the REAL
// web reducer (apps/editor-ui/src/features/editor/engine/engine-core.ts) and
// dumps the resulting project for diffing against the native store.
//
// Run: cd apps/editor-ui && ./node_modules/.bin/tsx ../../verify/parity/replay-web.ts

import fs from "node:fs";
import path from "node:path";
import {
  createEmptyProject,
  EngineStoreClass,
} from "../../apps/editor-ui/src/features/editor/engine/engine-core";

const dir = process.env.PARITY_DIR ?? process.cwd();
const seq = JSON.parse(fs.readFileSync(path.join(dir, "sequence.json"), "utf8"));

// Same explicit name the native runner uses (Store::new("Untitled video")),
// so the constructor argument can't masquerade as a reducer difference.
const initial = createEmptyProject({ name: "Untitled video" });
const store = new EngineStoreClass(initial);

const tracks = Object.values(initial.tracks) as any[];
const video = tracks.find((t) => t.type === "video" && t.order === 0);
const audio = tracks.find((t) => t.type === "audio" && t.order === 1);
if (!video || !audio) throw new Error("default V1/A1 lanes not found");

// The default lane ids are nanoid() at init, so the sequence refers to them
// symbolically and each runner resolves them against its own project.
const subst = (v: any): any => {
  if (typeof v === "string") {
    if (v === "@video") return video.id;
    if (v === "@audio") return audio.id;
    return v;
  }
  if (Array.isArray(v)) return v.map(subst);
  if (v && typeof v === "object") {
    const out: Record<string, any> = {};
    for (const [k, vv] of Object.entries(v)) out[k] = subst(vv);
    return out;
  }
  return v;
};

for (const action of seq.actions) {
  store.dispatch(subst(action) as any);
}

fs.writeFileSync(
  path.join(dir, "web-project.json"),
  JSON.stringify(store.getState(), null, 2),
);
console.log(`web: dispatched ${seq.actions.length} actions -> web-project.json`);
