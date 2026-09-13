"use client";

// handoff-telemetry-hud.tsx
//
// Fixed, screenshot-friendly overlay that displays the live transition-handoff
// state. Polls the shared `handoffTelemetry` object so it does not depend on
// React re-renders or on console capture (which has been unreliable).

import React, { useEffect, useState } from "react";
import { handoffTelemetry } from "./handoff-telemetry";
import type { ClipSourceProbe } from "./get-clip-source";

function Row({ k, v, color }: { k: string; v: string; color?: string }) {
  return (
    <div style={{ display: "flex", justifyContent: "space-between", gap: 12 }}>
      <span style={{ color: "#9ad" }}>{k}</span>
      <span style={{ color: color ?? "#eee" }}>{v}</span>
    </div>
  );
}

// Decisive plain-cut readout. Two distinct failure modes:
//   wrap:N  -> the whole <Sequence>/AbsoluteFill is unmounted (hold/filter bug)
//   wrap:Y vid:N -> wrapper mounted (hold working) but the <Video> component
//                   tore down the inner <video> element at the clip's logical end
//   wrap:Y vid:Y -> element present; readyState/videoWidth tell if it's paintable
function CutClipRow({ label, probe }: { label: string; probe: ClipSourceProbe | null }) {
  if (!probe) return <Row k={label} v="n/a" />;
  const wrap = probe.containerExists;
  const el = probe.elementExists;
  const color = !wrap
    ? "#f55"
    : !el
      ? "#fc6"
      : (probe.readyState ?? 0) >= 2 && (probe.videoWidth ?? 0) > 0
        ? "#4f4"
        : "#fc6";
  const v = `wrap:${wrap ? "Y" : "N"} vid:${el ? "Y" : "N"} ${probe.elementKind} rs${
    probe.readyState ?? "?"
  }${probe.seeking ? " seek" : ""}${probe.ended ? " ended" : ""} w${probe.videoWidth ?? 0} ${
    probe.paintRectWidth
  }x${probe.paintRectHeight}`;
  return <Row k={label} v={v} color={color} />;
}

export function HandoffTelemetryHUD() {
  const [snap, setSnap] = useState({ ...handoffTelemetry });

  useEffect(() => {
    const id = window.setInterval(() => {
      setSnap({ ...handoffTelemetry });
    }, 80);
    return () => window.clearInterval(id);
  }, []);

  const deltaColor =
    snap.deltaMs == null ? "#888" : Math.abs(snap.deltaMs) <= 40 ? "#4f4" : "#f55";

  return (
    <div
      style={{
        position: "fixed",
        top: 8,
        right: 8,
        zIndex: 99999,
        background: "rgba(0,0,0,0.8)",
        color: "#eee",
        font: "12px/1.45 ui-monospace, Menlo, Consolas, monospace",
        padding: "8px 10px",
        borderRadius: 6,
        pointerEvents: "none",
        minWidth: 250,
        border: "1px solid #444",
      }}
    >
      <div style={{ color: "#6cf", fontWeight: 700, marginBottom: 4 }}>
        HANDOFF TELEMETRY {snap.active ? "●" : "○"}
      </div>
      <Row k="playhead" v={`${snap.playheadMs.toFixed(1)} ms`} />
      <Row k="overlap" v={`${snap.overlapStart.toFixed(0)}–${snap.overlapEnd.toFixed(0)} ms`} />
      <Row k="inWebGLOverlap" v={String(snap.inWebGLOverlap)} />
      <div style={{ borderTop: "1px solid #444", margin: "4px 0" }} />
      <Row
        k="activeClips"
        v={String(snap.activeClipCount)}
        color={snap.activeClipCount === 0 ? "#f55" : "#4f4"}
      />
      <Row
        k="renderedLayers"
        v={String(snap.renderedLayerCount)}
        color={snap.activeClipCount > 0 && snap.renderedLayerCount < snap.activeClipCount ? "#f55" : "#4f4"}
      />
      <Row
        k="emptyWindow"
        v={String(snap.emptyWindow)}
        color={snap.emptyWindow ? "#f55" : "#4f4"}
      />
      <div style={{ borderTop: "1px solid #444", margin: "4px 0" }} />
      <div style={{ color: "#f95", fontWeight: 700, marginBottom: 2 }}>
        CUT DIAGNOSTIC {snap.cutDiagnostic ? `f${snap.cutDiagnostic.frame}` : "—"}
      </div>
      {snap.cutDiagnostic ? (
        <>
          <Row
            k="holdIds"
            v={snap.cutDiagnostic.boundaryHoldClipIds.join(",") || "none"}
          />
          <Row
            k="activeIds"
            v={snap.cutDiagnostic.activeClipIds.join(",") || "n/a"}
            color={snap.cutDiagnostic.activeClipIds.length ? "#9ad" : "#f55"}
          />
          <Row
            k="domIds"
            v={snap.cutDiagnostic.renderedClipIds.join(",") || "EMPTY"}
            color={
              (snap.cutDiagnostic.renderedClipIds?.length ?? 0) === 0
                ? "#f55"
                : (snap.cutDiagnostic.activeClipIds ?? []).every((id) =>
                      (snap.cutDiagnostic?.renderedClipIds ?? []).includes(id),
                    )
                  ? "#4f4"
                  : "#fc6"
            }
          />
          <CutClipRow label="OUT.el" probe={snap.cutDiagnostic.outgoing} />
          <CutClipRow label="IN.el" probe={snap.cutDiagnostic.incoming} />
        </>
      ) : (
        <Row k="cut" v="no gap yet" />
      )}
      <div style={{ borderTop: "1px solid #444", margin: "4px 0" }} />
      <div style={{ color: "#f95", fontWeight: 700, marginBottom: 2 }}>
        PLAYBACK SYNC
      </div>
      <Row
        k="playSync"
        v={`${snap.playbackSyncMax.toFixed(3)} s`}
        color={snap.playbackSyncMax > 0.08 ? "#f55" : "#4f4"}
      />
      <Row
        k="frameSkip"
        v={snap.playbackFrameSkip == null ? "n/a" : `${snap.playbackFrameSkip} f`}
        color={snap.playbackFrameSkip != null && Math.abs(snap.playbackFrameSkip) > 1.5 ? "#f55" : "#4f4"}
      />
      <Row
        k="cachedExp"
        v={String(snap.cachedExpected)}
        color={snap.cachedExpected ? "#6cf" : "#888"}
      />
      <Row
        k="cachedPaint"
        v={String(snap.cachedPainting)}
        color={snap.cachedPainting ? "#4f4" : "#fc6"}
      />
      <Row
        k="livePaint"
        v={String(snap.livePainting)}
        color={snap.livePainting ? "#4f4" : "#fc6"}
      />
      <Row
        k="holdFrame"
        v={String(snap.holdCachedFrame)}
        color={snap.holdCachedFrame ? "#6cf" : "#888"}
      />
      <Row
        k="awaitLive"
        v={String(snap.awaitingLivePaint)}
        color={snap.awaitingLivePaint ? "#fc6" : "#888"}
      />
      <div style={{ borderTop: "1px solid #444", margin: "4px 0" }} />
      <div style={{ color: "#f95", fontWeight: 700, marginBottom: 2 }}>
        CUT HANDOFF
      </div>
      <Row
        k="sameElement"
        v={snap.cutVidIdentity ? String(snap.cutVidIdentity.sameElement) : "n/a"}
        color={
          snap.cutVidIdentity && !snap.cutVidIdentity.sameElement ? "#fc6" : "#888"
        }
      />
      <Row
        k="outVidId"
        v={
          snap.cutVidIdentity
            ? `${snap.cutVidIdentity.outgoingVidId} (age ${snap.cutVidIdentity.outgoingAgeMs?.toFixed(0) ?? "?"})`
            : "n/a"
        }
      />
      <Row
        k="inVidId"
        v={
          snap.cutVidIdentity
            ? `${snap.cutVidIdentity.incomingVidId} (age ${snap.cutVidIdentity.incomingAgeMs?.toFixed(0) ?? "?"})`
            : "n/a"
        }
        color={
          snap.cutVidIdentity && (snap.cutVidIdentity.incomingAgeMs ?? 9999) < 30
            ? "#f55"
            : "#4f4"
        }
      />
      <Row
        k="inReady"
        v={String(snap.cutIncomingReadyState)}
        color={snap.cutIncomingReadyState >= 2 ? "#4f4" : "#f55"}
      />
      <Row
        k="inSeek"
        v={String(snap.cutIncomingSeeking)}
        color={snap.cutIncomingSeeking ? "#f55" : "#4f4"}
      />
      <Row
        k="inCurMs"
        v={snap.cutIncomingCurrentTimeMs == null ? "n/a" : `${snap.cutIncomingCurrentTimeMs.toFixed(1)}`}
      />
      <Row k="inWidth" v={String(snap.cutIncomingVideoWidth)} />
      <Row
        k="pacingHold"
        v={String(snap.cutMediaPacing.holding)}
        color={snap.cutMediaPacing.holding ? "#fc6" : "#888"}
      />
      <Row
        k="pacingFailOpen"
        v={String(snap.cutMediaPacing.releasedFailOpen)}
        color={snap.cutMediaPacing.releasedFailOpen ? "#f55" : "#888"}
      />
      <Row
        k="auCachedPaused"
        v={String(snap.audioCachedPaused)}
        color={snap.audioCachedPaused ? "#f55" : "#4f4"}
      />
      <Row
        k="auLivePaused"
        v={String(snap.audioLivePaused)}
        color={snap.audioLivePaused ? "#f55" : "#4f4"}
      />
      <Row
        k="audioDrop"
        v={String(snap.audioDropWindow)}
        color={snap.audioDropWindow ? "#f55" : "#4f4"}
      />
      <Row k="compositorReady" v={String(snap.compositorReady)} />
      <Row
        k="sourcesReady"
        v={String(snap.sourcesReady)}
        color={snap.sourcesReady ? "#4f4" : "#f55"}
      />
      <Row
        k="smFirstFrame"
        v={snap.smHasRenderedFirstFrame == null ? "n/a" : String(snap.smHasRenderedFirstFrame)}
        color={snap.smHasRenderedFirstFrame ? "#4f4" : "#f55"}
      />
      <Row
        k="lastRender"
        v={snap.lastRenderResult}
        color={snap.lastRenderResult === "FRAME_RENDERED" ? "#4f4" : "#fc6"}
      />
      <Row k="firstFrameReason" v={snap.firstFrameReason} color={snap.firstFrameReason === "OK" ? "#4f4" : "#fc6"} />
      <Row k="boundaryFired" v={String(snap.boundaryFired)} />
      <Row k="boundarySrc" v={`${snap.boundarySourceMs.toFixed(1)} ms`} />
      <Row
        k="domB.currentTime"
        v={snap.domBCurrentTimeMs == null ? "n/a" : `${snap.domBCurrentTimeMs.toFixed(1)} ms`}
      />
      <Row k="delta" v={snap.deltaMs == null ? "n/a" : `${snap.deltaMs.toFixed(1)} ms`} color={deltaColor} />
      <Row k="domBReady" v={String(snap.domBReady)} />
      <Row k="outSrc" v={String(snap.outSourceType)} color={snap.outSourceType === "DOM" ? "#4f4" : "#fc6"} />
      <Row k="inSrc" v={String(snap.inSourceType)} color={snap.inSourceType === "DOM" ? "#4f4" : "#fc6"} />
      <Row k="outRC/inRC" v={`${snap.outRenderCount}/${snap.inRenderCount}`} />
      <div style={{ borderTop: "1px solid #444", margin: "4px 0" }} />
      <Row k="bElementId" v={String(snap.bElementId)} color={snap.bElementId ? "#6cf" : "#888"} />
      <Row
        k="bMountCount"
        v={String(snap.bMountCount)}
        color={snap.bMountCount > 1 ? "#f55" : "#4f4"}
      />
      {snap.note ? (
        <div style={{ color: "#fc6", marginTop: 4 }}>{snap.note}</div>
      ) : null}
    </div>
  );
}
