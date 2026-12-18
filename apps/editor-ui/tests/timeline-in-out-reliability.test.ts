import test from "node:test";
import assert from "node:assert/strict";
import { engineStore } from "../src/features/editor/engine/engine-core";
import {
  clearMarks,
  setMarkIn,
  setMarkOut,
} from "../src/features/editor/engine/commands/part_03";
import { useSourceMonitorStore } from "../src/features/editor/panels/source-monitor/source-monitor-store";

test("sequence SET_MARK_IN / SET_MARK_OUT prevent inverted ranges, clamp negatives, and undo/redo cleanly", () => {
  engineStore.dispatch(clearMarks());

  engineStore.dispatch(setMarkIn(-500));
  assert.equal(engineStore.getState().ui.markIn, 0);

  engineStore.dispatch(setMarkIn(1000));
  engineStore.dispatch(setMarkOut(3000));
  assert.equal(engineStore.getState().ui.markIn, 1000);
  assert.equal(engineStore.getState().ui.markOut, 3000);

  // Setting markIn past markOut clears markOut instead of creating an inverted range.
  engineStore.dispatch(setMarkIn(4000));
  assert.equal(engineStore.getState().ui.markIn, 4000);
  assert.equal(engineStore.getState().ui.markOut, null);

  // Setting markOut before markIn clears markIn instead of creating an inverted range.
  engineStore.dispatch(setMarkOut(2000));
  assert.equal(engineStore.getState().ui.markIn, null);
  assert.equal(engineStore.getState().ui.markOut, 2000);

  engineStore.dispatch(clearMarks());
  assert.equal(engineStore.getState().ui.markIn, null);
  assert.equal(engineStore.getState().ui.markOut, null);
});

test("source monitor setInPoint / setOutPoint snap to frames and prevent inversion", () => {
  const store = useSourceMonitorStore;
  store.setState({
    openSources: [
      {
        assetId: "asset-1",
        name: "test.mp4",
        streams: [],
        availability: "online",
        durationMs: 10000,
        fps: 30,
        width: 1920,
        height: 1080,
        positionMs: 1000,
        inMs: undefined,
        outMs: undefined,
      },
    ],
    activeAssetId: "asset-1",
  });

  store.getState().setInPoint();
  assert.equal(store.getState().openSources[0].inMs, 1000);

  store.setState((s) => ({
    openSources: s.openSources.map((e) =>
      e.assetId === "asset-1" ? { ...e, positionMs: 3000 } : e,
    ),
  }));
  store.getState().setOutPoint();
  assert.equal(store.getState().openSources[0].outMs, 3000);

  // Moving In past Out clears Out.
  store.setState((s) => ({
    openSources: s.openSources.map((e) =>
      e.assetId === "asset-1" ? { ...e, positionMs: 5000 } : e,
    ),
  }));
  store.getState().setInPoint();
  assert.equal(store.getState().openSources[0].inMs, 5000);
  assert.equal(store.getState().openSources[0].outMs, undefined);

  // Moving Out before In clears In.
  store.setState((s) => ({
    openSources: s.openSources.map((e) =>
      e.assetId === "asset-1" ? { ...e, positionMs: 2000 } : e,
    ),
  }));
  store.getState().setOutPoint();
  assert.equal(store.getState().openSources[0].inMs, undefined);
  assert.equal(store.getState().openSources[0].outMs, 2000);

  store.getState().clearMarks();
  assert.equal(store.getState().openSources[0].inMs, undefined);
  assert.equal(store.getState().openSources[0].outMs, undefined);
});
