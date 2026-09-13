import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { EngineStoreClass, createEmptyProject, nanoid, type Clip, type Track, type Project } from "../src/features/editor/engine/engine-core";
import { rippleDelete } from "../src/features/editor/engine/commands";
import { normalizeIntervals, getRetainedSegments, displacementAt } from "../src/features/editor/engine/ripple-delete/intervals";
import { planRippleDelete } from "../src/features/editor/engine/ripple-delete/plan";

function makeTrack(id: string, name: string, order: number, locked = false): Track {
  return {
    id,
    type: name.startsWith("V") ? "video" : name.startsWith("A") ? "audio" : name.startsWith("S") ? "caption" : name.startsWith("T") ? "text" : "video",
    group: name.startsWith("S") ? "subtitle" : name.startsWith("T") ? "text" : name.startsWith("A") ? "audio" : "video",
    name,
    order,
    locked,
    muted: false,
    hidden: false,
    clipIds: [],
  };
}

function makeClip(over: Partial<Clip> & { id: string; trackId: string; display: { from: number; to: number } }): Clip {
  return {
    type: "video",
    name: over.name ?? over.id,
    trim: { from: 0, to: over.display.to - over.display.from },
    transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    details: {},
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
    sourceDuration: 60,
    ...over,
  } as unknown as Clip;
}

function createProjectWithTracks(tracks: Track[], clips: Clip[]): Project {
  const base = createEmptyProject();
  // Clear default tracks
  const proj: Project = {
    ...base,
    tracks: {},
    clips: {},
    sequences: { ...base.sequences },
    timelineMarkers: [],
    keyframesByClip: {},
  };
  const seqId = proj.rootSequenceId;
  const seq = proj.sequences[seqId];
  seq.trackIds = tracks.map((t) => t.id);
  seq.fps = 30;
  // Ensure sequence duration is large enough to avoid playhead clamping in tests
  seq.duration = 120_000;
  for (const t of tracks) proj.tracks[t.id] = { ...t, clipIds: [] };
  for (const c of clips) {
    proj.clips[c.id] = c;
    const t = proj.tracks[c.trackId];
    if (t) t.clipIds.push(c.id);
  }
  return proj;
}

// ── Interval tests ──
describe("normalizeIntervals", () => {
  test("sorts and merges overlapping", () => {
    assert.deepEqual(normalizeIntervals([{ from: 20, to: 30 }, { from: 5, to: 10 }, { from: 8, to: 15 }]), [
      { from: 5, to: 15 },
      { from: 20, to: 30 },
    ]);
  });
  test("merges adjacent touching intervals", () => {
    assert.deepEqual(normalizeIntervals([{ from: 5, to: 10 }, { from: 10, to: 20 }]), [{ from: 5, to: 20 }]);
  });
  test("filters zero-length", () => {
    assert.deepEqual(normalizeIntervals([{ from: 10, to: 10 }, { from: 5, to: 15 }]), [{ from: 5, to: 15 }]);
  });
  test("getRetainedSegments exact boundary not overlap", () => {
    const segs = getRetainedSegments(0, 10, [{ from: 10, to: 20 }]);
    assert.deepEqual(segs, [{ from: 0, to: 10 }]);
  });
  test("displacementAt cumulative", () => {
    const intervals = [{ from: 5, to: 10 }, { from: 20, to: 30 }] as const;
    assert.equal(displacementAt(4, intervals as any), 0);
    assert.equal(displacementAt(12, intervals as any), 5);
    assert.equal(displacementAt(25, intervals as any), 5);
    assert.equal(displacementAt(40, intervals as any), 15);
  });
});

// ── Single-track basic ──
describe("single-track ripple", () => {
  test("delete isolated clip and shift later clips", () => {
    const t1 = makeTrack("t1", "V1", 0);
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 0, to: 10_000 } });
    const b = makeClip({ id: "b", trackId: "t1", display: { from: 10_000, to: 20_000 } });
    const c = makeClip({ id: "c", trackId: "t1", display: { from: 20_000, to: 30_000 } });
    const proj = createProjectWithTracks([t1], [a, b, c]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    const s = store.getState();
    assert.ok(!s.clips["b"], "b deleted");
    assert.equal(s.clips["c"].display.from, 10_000);
    assert.equal(s.clips["c"].display.to, 20_000);
    assert.equal(s.clips["a"].display.from, 0);
  });

  test("partial right overlap trims clip", () => {
    const t1 = makeTrack("t1", "V1", 0);
    // Clip [5,15] delete [10,20] -> retained [5,10]
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 5_000, to: 15_000 }, trim: { from: 0, to: 10_000 } });
    const proj = createProjectWithTracks([t1], [a]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    const s = store.getState();
    assert.ok(s.clips["a"]);
    assert.equal(s.clips["a"].display.from, 5_000);
    assert.equal(s.clips["a"].display.to, 10_000);
    assert.equal(s.clips["a"].trim.to, 5_000); // 0 + (10k-5k)*1
  });

  test("partial left overlap trims and moves", () => {
    const t1 = makeTrack("t1", "V1", 0);
    // Clip [15,25] delete [10,20] -> retained [20,25] -> new [10,15]
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 15_000, to: 25_000 }, trim: { from: 0, to: 10_000 } });
    const proj = createProjectWithTracks([t1], [a]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    const s = store.getState();
    assert.equal(s.clips["a"].display.from, 10_000);
    assert.equal(s.clips["a"].display.to, 15_000);
  });

  test("clip spanning deletion splits", () => {
    const t1 = makeTrack("t1", "V1", 0);
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 0, to: 30_000 }, trim: { from: 0, to: 30_000 } });
    const proj = createProjectWithTracks([t1], [a]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    const s = store.getState();
    assert.ok(!s.clips["a"]);
    const clips = Object.values(s.clips) as Clip[];
    assert.equal(clips.length, 2);
    const sorted = clips.sort((x, y) => x.display.from - y.display.from);
    assert.equal(sorted[0].display.from, 0);
    assert.equal(sorted[0].display.to, 10_000);
    assert.equal(sorted[1].display.from, 10_000);
    assert.equal(sorted[1].display.to, 20_000);
  });

  test("multiple regions cumulative", () => {
    const t1 = makeTrack("t1", "V1", 0);
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 0, to: 5_000 } });
    const b = makeClip({ id: "b", trackId: "t1", display: { from: 5_000, to: 15_000 } });
    const c = makeClip({ id: "c", trackId: "t1", display: { from: 15_000, to: 25_000 } });
    const d = makeClip({ id: "d", trackId: "t1", display: { from: 25_000, to: 35_000 } });
    const proj = createProjectWithTracks([t1], [a, b, c, d]);
    const store = new EngineStoreClass(proj);
    // Delete [5,10] and [20,25] -> total 10s
    store.dispatch(
      rippleDelete(
        [
          { from: 5_000, to: 10_000 },
          { from: 20_000, to: 25_000 },
        ],
        { mode: "all-unlocked" }
      )
    );
    const s = store.getState();
    // d was at 25k, after both deletions should be at 15k (25-10)
    assert.equal(s.clips["d"].display.from, 15_000);
  });
});

// ── Multi-track ──
describe("multi-track", () => {
  test("all-unlocked affects all tracks", () => {
    const v1 = makeTrack("v1", "V1", 0);
    const a1 = makeTrack("a1", "A1", 1);
    const cap = makeTrack("s1", "S1", 2);
    cap.type = "caption" as Track["type"];
    cap.group = "subtitle" as Track["group"];
    const vc = makeClip({ id: "vc", trackId: "v1", display: { from: 10_000, to: 20_000 } });
    const ac = makeClip({ id: "ac", trackId: "a1", display: { from: 10_000, to: 20_000 }, type: "audio" as Clip["type"] });
    const cc = makeClip({ id: "cc", trackId: "s1", display: { from: 10_000, to: 20_000 }, type: "caption" as Clip["type"] });
    const later = makeClip({ id: "later", trackId: "v1", display: { from: 20_000, to: 30_000 } });
    const proj = createProjectWithTracks([v1, a1, cap], [vc, ac, cc, later]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    const s = store.getState();
    assert.ok(!s.clips["vc"] && !s.clips["ac"] && !s.clips["cc"]);
    assert.equal(s.clips["later"].display.from, 10_000);
  });

  test("selected-tracks excludes others", () => {
    const v1 = makeTrack("v1", "V1", 0);
    const a1 = makeTrack("a1", "A1", 1);
    const vc = makeClip({ id: "vc", trackId: "v1", display: { from: 10_000, to: 20_000 } });
    const ac = makeClip({ id: "ac", trackId: "a1", display: { from: 5_000, to: 25_000 }, type: "audio" as Clip["type"] });
    const proj = createProjectWithTracks([v1, a1], [vc, ac]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "selected-tracks", trackIds: ["v1"] }, { preserveLinkedSync: false }));
    const s = store.getState();
    assert.ok(!s.clips["vc"]);
    // audio not in scope, should be untouched (still 5-25)
    assert.equal(s.clips["ac"].display.from, 5_000);
    assert.equal(s.clips["ac"].display.to, 25_000);
  });
});

// ── Locked tracks ──
describe("locked tracks", () => {
  test("locked track not modified", () => {
    const v1 = makeTrack("v1", "V1", 0);
    const a1 = makeTrack("a1", "A1", 1, true); // locked
    const vc = makeClip({ id: "vc", trackId: "v1", display: { from: 10_000, to: 20_000 } });
    const ac = makeClip({ id: "ac", trackId: "a1", display: { from: 10_000, to: 20_000 }, type: "audio" as Clip["type"] });
    const laterV = makeClip({ id: "laterV", trackId: "v1", display: { from: 20_000, to: 30_000 } });
    const laterA = makeClip({ id: "laterA", trackId: "a1", display: { from: 20_000, to: 30_000 }, type: "audio" as Clip["type"] });
    const proj = createProjectWithTracks([v1, a1], [vc, ac, laterV, laterA]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    const s = store.getState();
    assert.ok(!s.clips["vc"]);
    assert.ok(s.clips["ac"], "locked audio not deleted");
    assert.equal(s.clips["laterV"].display.from, 10_000);
    assert.equal(s.clips["laterA"].display.from, 20_000, "locked track not rippled");
  });
});

// ── Linked media ──
describe("linked media", () => {
  test("linked pair both trimmed and shifted together", () => {
    const v1 = makeTrack("v1", "V1", 0);
    const a1 = makeTrack("a1", "A1", 1);
    const gid = "link1";
    const v = makeClip({ id: "v", trackId: "v1", display: { from: 0, to: 30_000 }, linkGroupId: gid });
    const a = makeClip({ id: "a", trackId: "a1", display: { from: 0, to: 30_000 }, type: "audio" as Clip["type"], linkGroupId: gid });
    const proj = createProjectWithTracks([v1, a1], [v, a]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    const s = store.getState();
    const clips = Object.values(s.clips) as Clip[];
    assert.equal(clips.length, 4);
    // Each original split into 2
    const vClips = clips.filter((c) => c.trackId === "v1").sort((x, y) => x.display.from - y.display.from);
    const aClips = clips.filter((c) => c.trackId === "a1").sort((x, y) => x.display.from - y.display.from);
    assert.equal(vClips[0].display.to, 10_000);
    assert.equal(vClips[1].display.from, 10_000);
    assert.equal(aClips[0].display.to, 10_000);
    assert.equal(aClips[1].display.from, 10_000);
    // Linked groups: first segment pair share group, second pair share another
    assert.ok(vClips[0].linkGroupId && vClips[0].linkGroupId === aClips[0].linkGroupId);
    assert.ok(vClips[1].linkGroupId && vClips[1].linkGroupId === aClips[1].linkGroupId);
    assert.notEqual(vClips[0].linkGroupId, vClips[1].linkGroupId);
  });

  test("linked partner excluded but preserveLinkedSync pulls it in", () => {
    const v1 = makeTrack("v1", "V1", 0);
    const a1 = makeTrack("a1", "A1", 1);
    const gid = "g2";
    const v = makeClip({ id: "v", trackId: "v1", display: { from: 10_000, to: 20_000 }, linkGroupId: gid });
    const a = makeClip({ id: "a", trackId: "a1", display: { from: 10_000, to: 20_000 }, type: "audio" as Clip["type"], linkGroupId: gid });
    const proj = createProjectWithTracks([v1, a1], [v, a]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "selected-tracks", trackIds: ["v1"] })); // preserveLinkedSync defaults true
    const s = store.getState();
    assert.ok(!s.clips["v"] && !s.clips["a"], "linked audio pulled in");
  });

  test("linked locked partner not modified", () => {
    const v1 = makeTrack("v1", "V1", 0);
    const a1 = makeTrack("a1", "A1", 1, true);
    const gid = "g3";
    const v = makeClip({ id: "v", trackId: "v1", display: { from: 10_000, to: 20_000 }, linkGroupId: gid });
    const a = makeClip({ id: "a", trackId: "a1", display: { from: 10_000, to: 20_000 }, type: "audio" as Clip["type"], linkGroupId: gid });
    const proj = createProjectWithTracks([v1, a1], [v, a]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "selected-tracks", trackIds: ["v1"] }));
    const s = store.getState();
    assert.ok(!s.clips["v"]);
    assert.ok(s.clips["a"], "locked linked audio protected");
  });
});

// ── Empty range ──
describe("empty range ripple", () => {
  test("gap with no clips still ripples downstream", () => {
    const t1 = makeTrack("t1", "V1", 0);
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 0, to: 5_000 } });
    const b = makeClip({ id: "b", trackId: "t1", display: { from: 20_000, to: 30_000 } });
    const proj = createProjectWithTracks([t1], [a, b]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 5_000, to: 20_000 }], { mode: "all-unlocked" }));
    const s = store.getState();
    assert.equal(s.clips["b"].display.from, 5_000);
    assert.equal(s.clips["b"].display.to, 15_000);
  });
});

// ── Playhead / selection / markers ──
describe("playhead and selection", () => {
  test("playhead after deletion shifts", () => {
    const t1 = makeTrack("t1", "V1", 0);
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 0, to: 10_000 } });
    const b = makeClip({ id: "b", trackId: "t1", display: { from: 20_000, to: 30_000 } });
    const base = createProjectWithTracks([t1], [a, b]);
    base.ui.playheadTime = 25_000;
    const store = new EngineStoreClass(base);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    assert.equal(store.getState().ui.playheadTime, 15_000);
  });
  test("playhead inside deletion moves to start", () => {
    const t1 = makeTrack("t1", "V1", 0);
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 0, to: 30_000 } });
    const base = createProjectWithTracks([t1], [a]);
    base.ui.playheadTime = 15_000;
    const store = new EngineStoreClass(base);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    assert.equal(store.getState().ui.playheadTime, 10_000);
  });
  test("selection of deleted clip cleared, split pieces selected", () => {
    const t1 = makeTrack("t1", "V1", 0);
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 10_000, to: 20_000 } });
    const b = makeClip({ id: "b", trackId: "t1", display: { from: 0, to: 30_000 } });
    const base = createProjectWithTracks([t1], [a, b]);
    base.ui.selection = ["a"];
    const store = new EngineStoreClass(base);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    assert.deepEqual(store.getState().ui.selection, []);
  });
});

// ── Playback rate ──
describe("playbackRate", () => {
  test("trim compensates for playbackRate", () => {
    const t1 = makeTrack("t1", "V1", 0);
    // 2x rate: display 5s corresponds to 10s source
    const a = makeClip({
      id: "a",
      trackId: "t1",
      display: { from: 0, to: 5_000 },
      trim: { from: 0, to: 10_000 },
      details: { playbackRate: 2 },
    } as any);
    // Delete [2,4]s display -> retained [0,2] and [4,5] display; trim should scale
    const proj = createProjectWithTracks([t1], [a]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 2_000, to: 4_000 }], { mode: "all-unlocked" }));
    const clips = Object.values(store.getState().clips) as Clip[];
    assert.equal(clips.length, 2);
    const sorted = clips.sort((x, y) => x.display.from - y.display.from);
    // First clip trim [0,4000] (2*2k), second [8000,10000] — allow tiny floating error
    assert.equal(sorted[0].trim.from, 0);
    assert.ok(Math.abs(sorted[0].trim.to - 4_000) < 0.001, `trim.to ${sorted[0].trim.to} ≈ 4000`);
    assert.ok(Math.abs(sorted[1].trim.from - 8_000) < 0.001, `trim.from ${sorted[1].trim.from} ≈ 8000`);
    assert.equal(sorted[1].trim.to, 10_000);
  });
});

// ── Undo/Redo + determinism ──
describe("undo/redo and determinism", () => {
  test("single undo restores original", () => {
    const t1 = makeTrack("t1", "V1", 0);
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 10_000, to: 20_000 } });
    const b = makeClip({ id: "b", trackId: "t1", display: { from: 20_000, to: 30_000 } });
    const proj = createProjectWithTracks([t1], [a, b]);
    const store = new EngineStoreClass(proj);
    const before = JSON.stringify(Object.keys(store.getState().clips).sort());
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    assert.ok(!store.getState().clips["a"]);
    store.undo();
    const afterUndo = JSON.stringify(Object.keys(store.getState().clips).sort());
    assert.equal(afterUndo, before);
    store.redo();
    assert.ok(!store.getState().clips["a"]);
  });

  test("plan is deterministic", () => {
    const t1 = makeTrack("t1", "V1", 0);
    const a = makeClip({ id: "a", trackId: "t1", display: { from: 0, to: 30_000 }, trim: { from: 0, to: 30_000 } });
    const proj = createProjectWithTracks([t1], [a]);
    const p1 = planRippleDelete(proj, { regions: [{ from: 10_000, to: 20_000 }], scope: { mode: "all-unlocked" } });
    const p2 = planRippleDelete(proj, { regions: [{ from: 10_000, to: 20_000 }], scope: { mode: "all-unlocked" } });
    assert.equal(p1.summary.removedMs, p2.summary.removedMs);
    assert.equal(p1.deletes.length, p2.deletes.length);
    assert.equal(p1.creates.length, p2.creates.length);
    assert.deepEqual(p1.regions, p2.regions);
  });

  test("context-menu overlap bug fixed: overlapping later clip is trimmed not just shifted", () => {
    // Old bug: later clip overlapping deletion tail was shifted by full duration
    // New: it should be trimmed
    const t1 = makeTrack("t1", "V1", 0);
    const del = makeClip({ id: "del", trackId: "t1", display: { from: 10_000, to: 20_000 } });
    const overlap = makeClip({ id: "overlap", trackId: "t1", display: { from: 15_000, to: 25_000 }, trim: { from: 0, to: 10_000 } });
    const proj = createProjectWithTracks([t1], [del, overlap]);
    const store = new EngineStoreClass(proj);
    store.dispatch(rippleDelete([{ from: 10_000, to: 20_000 }], { mode: "all-unlocked" }));
    const s = store.getState();
    assert.ok(!s.clips["del"]);
    // overlap originally 15-25, delete 10-20 => retained 20-25 => new 10-15
    assert.equal(s.clips["overlap"].display.from, 10_000);
    assert.equal(s.clips["overlap"].display.to, 15_000);
  });
});
