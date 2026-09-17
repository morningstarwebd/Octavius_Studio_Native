/**
 * preview-mixer.ts — PER-CLIP real-time audio-effect preview.
 *
 * Replaces the old single master-insert path. The editor splits a video+audio
 * import into a `type:"video"` clip (embedded audio volume forced to 0) and a
 * `type:"audio"` clip carrying the extracted audio file, both sharing the same
 * timeline window. Preview must process EACH clip through its OWN compiled rack
 * and mix the results — exactly the topology the export renderer uses — so that:
 *
 *   Voice(audio clip) → Compressor
 *   Music(audio clip) → Reverb
 *   SFX(audio clip)   → Delay
 *
 * are independent, not a shared reverb slapped after a mix.
 *
 * Design
 * ------
 *   For every active audio clip at the playhead:
 *     <audio src=clip.details.src>
 *        → MediaElementAudioSourceNode
 *        → compileClipEffects() rack        (SAME compiler as export)
 *        → masterGain → destination
 *   Clips are mixed by the masterGain sum.
 *
 *   • The dedicated audio clip wins over a video clip's embedded audio when
 *     their windows overlap (the video's embedded audio is intentionally
 *     volume-0 in the engine, so it is not a real source).
 *   • The legacy cached <audio> element is MUTED only while the mixer is
 *     actually driving audio, preventing duplicate embedded audio.
 *   • Safety: if AudioContext is unavailable, or the mixer ends up with no
 *     working entries, the legacy element is UNMUTED and left to play natively
 *     (graceful degradation — audio never disappears).
 *   • Transport (play/pause/seek) stays driven by the element; we only set
 *     element.currentTime from the playhead, preserving A/V sync.
 *   • Effect signature is cached per clip so recompiles only happen on real
 *     param/toggle changes. Stale async compiles are dropped via a generation
 *     counter (never overwrite a newer clip state).
 */
import { compileClipEffects, AppliedEffectLike, type ClipEffectsResult } from "./graph/clip-effects";
import { isAudioEffectLive, getAnimatableAutomationParams, getAutomationBindings } from "../data/audio-effects";
import type { CompiledAudioChain } from "./graph/types";
import { engineStore } from "../engine/engine-core";
import { getKeyframesDirect, getKeyframesVersion } from "../store/use-keyframe-store";
import { resolveClipLanes, sampleLane } from "./automation/resolve-automation";
import { bindingRequirementsMet } from "./automation/types";
import {
  needsSourceMeasurement,
  measureSource,
  type SourceMeasurements,
} from "./measure/source-measure";

interface ClipEntry {
  el: HTMLAudioElement;
  srcNode: MediaElementAudioSourceNode | null;
  rack: CompiledAudioChain | null;
  url: string;
  sig: string;
  gen: number;
  /** Last playhead (ms) we saw, for genuine-seek detection. */
  lastPlayhead: number | null;
  /** True until the first alignment has been written to the element. */
  needsAlign: boolean;
  /** Passive observation taps. PARALLEL to the signal path, never inline. */
  dryAnalyser: AnalyserNode | null;
  wetAnalyser: AnalyserNode | null;
  /** Stereo-field taps: channel-split the (post-rack) wet and dry signals. */
  drySplitter: ChannelSplitterNode | null;
  wetSplitter: ChannelSplitterNode | null;
  dryL: AnalyserNode | null;
  dryR: AnalyserNode | null;
  wetL: AnalyserNode | null;
  wetR: AnalyserNode | null;
  /** Per-effect telemetry taps (input/output of each effect's own sub-graph). */
  telemetry: Map<string, { input: AnalyserNode; output: AnalyserNode }> | null;
  /** Last resolved lanes for direct per-tick sample (scrub/playback fallback). */
  lanes: Map<string, import("./automation/types").AutomationLane[]> | null;
  /** Last live set used to build the rack (for direct param lookup). */
  liveForLanes: AppliedEffectLike[] | null;
}

/** Passive observation taps exposed for visualization. All taps are parallel
 *  to the signal path — they can never alter or break playback. */
export interface AnalysisTaps {
  dry: AnalyserNode | null;
  wet: AnalyserNode | null;
  dryL: AnalyserNode | null;
  dryR: AnalyserNode | null;
  wetL: AnalyserNode | null;
  wetR: AnalyserNode | null;
}

/** Per-effect telemetry taps for a single effect on a clip. */
export interface EffectTelemetryTaps {
  input: AnalyserNode | null;
  output: AnalyserNode | null;
}

// Temporary diagnostic — counts ACTUAL currentTime assignments so we can prove
// the per-frame scrub loop is gone. Remove once playback is verified.
let __mixerSeekCount = 0;
let __unlockArmed = false;

// ── Transport classification + automation re-anchor (audible keyframes) ─────
// Two coupled contracts, one decision point:
//
// 1. TRANSPORT — "align ONCE on play start and on a GENUINE seek; free-run
//    otherwise". The store playhead advances at ~10Hz during playback
//    (STORE_INTERVAL_MS = 100ms), so the old `> 0.4` threshold compared
//    against MILLISECONDS tripped "seek" on every playback update and
//    rewrote el.currentTime 10×/sec (the repeating-audio stutter). A seek
//    threshold must be WELL ABOVE the playback cadence (250ms) and WELL
//    BELOW any deliberate jump.
//
// 2. AUTOMATION ANCHOR — lanes are scheduled against ctx.currentTime at rack
//    build (schedule-webaudio.ts, preview mode). The AudioContext clock keeps
//    running while the element is paused, so a rack built while paused has
//    every lane event in the past by the time playback starts — params freeze
//    and keyframed automation is SILENT. Any transport transition (play
//    start, resume, seek) must rebuild the rack so lanes re-anchor at the
//    current playhead.
//
// Pure function so both contracts are unit-testable without Web Audio.
export type TransportReason = "align" | "seek" | null;

export interface TransportInput {
  elPaused: boolean;
  isPlaying: boolean;
  playheadTime: number;
  lastPlayhead: number | null;
}

/** Playback store cadence (~100ms) — seeks below this are transport jitter. */
export const SEEK_THRESHOLD_MS = 250;

export function transportReason(input: TransportInput): TransportReason {
  // Play start / resume / entry created mid-playback: always align. This
  // guarantees the element starts exactly at the playhead (scrub-then-play
  // previously resumed from a stale position) and gives the rack a fresh
  // automation anchor.
  if (input.elPaused && input.isPlaying) return "align";
  if (
    !input.elPaused &&
    input.isPlaying &&
    input.lastPlayhead != null &&
    Math.abs(input.playheadTime - input.lastPlayhead) > SEEK_THRESHOLD_MS
  ) {
    return "seek";
  }
  return null;
}

/** True when the clip carries any effect-param keyframe tracks. Clips with
 *  only transform/visual keyframes never need an audio re-anchor. */
export function clipHasEffectKeyframes(
  tracks: Record<string, { keyframes: unknown[] }> | undefined
): boolean {
  if (!tracks) return false;
  for (const key of Object.keys(tracks)) {
    if (key.startsWith("effect.") && tracks[key]?.keyframes?.length) return true;
  }
  return false;
}

/** Param-only rack rebuilds (slider drags) debounce by this many ms: the rack
 *  is rebuilt once ~120ms after the LAST drag tick instead of 10-20×/sec.
 *  Transport/keyframe re-anchor rebuilds stay immediate. */
const PARAM_REBUILD_DEBOUNCE_MS = 120;

/** Clips already warned about orphaned sibling keyframe tracks (one-shot). */
const orphanKfWarned = new Set<string>();

/** Resolve the sibling clip (video↔audio split) that shares the same src. */
function findSiblingClip(clip: AnyClip): AnyClip | null {
  try {
    const state = engineStore.getState() as { clips?: Record<string, AnyClip> };
    const clips = (state.clips ?? {}) as Record<string, AnyClip>;
    for (const other of Object.values(clips)) {
      if (!other || other.id === clip.id) continue;
      if (!other.details?.src || other.details.src !== clip.details?.src) continue;
      return other;
    }
  } catch { /* ignore */ }
  return null;
}

function getEffectiveKfTracks(clip: AnyClip): Record<string, { keyframes: unknown[] }> | undefined {
  const primary = getKeyframesDirect()[clip.id];
  if (clipHasEffectKeyframes(primary)) return primary;
  const sib = findSiblingClip(clip);
  if (!sib) return primary;
  const sibTracks = getKeyframesDirect()[sib.id];
  if (clipHasEffectKeyframes(sibTracks)) return sibTracks;
  return primary;
}

function getEffectiveLive(clip: AnyClip, live: AppliedEffectLike[]): AppliedEffectLike[] {
  if (live.length > 0) return live;
  const sib = findSiblingClip(clip);
  if (!sib || !sib.appliedEffects?.length) return live;
  const sibLive = sib.appliedEffects.filter(
    (x) => x.enabled !== false && isAudioEffectLive(x.kind)
  );
  return sibLive.length > 0 ? sibLive : live;
}

/** The authoritative playhead is the ENGINE STORE, read at call time — never
 *  a render-closure value captured when a React effect ran. The caller's
 *  `playheadTime` can be hundreds of ms stale (player.tsx deps re-run only on
 *  render), which made the mixer write `el.currentTime` far behind the real
 *  playhead (audio "restarting" while effects sliders moved). CachedPlayback
 *  drivers already read the store imperatively; the mixer does the same. */
function livePlayheadMs(fallback: number): number {
  try {
    const ui = (engineStore.getState() as { ui?: { playheadTime?: number } }).ui;
    const t = ui?.playheadTime;
    return typeof t === "number" ? t : fallback;
  } catch {
    return fallback;
  }
}

type AnyClip = {
  id: string;
  type: string;
  display: { from: number; to: number };
  details?: { src?: string };
  appliedEffects?: AppliedEffectLike[];
};

function applyTransformDirect(v: number, t: string | undefined): number {
  switch (t) {
    case "db": return Math.pow(10, v / 20);
    case "negDb": return Math.pow(10, -v / 20);
    case "pct": return v / 100;
    case "invPct": return 1 - v / 100;
    case "msSec": return v / 1000;
    default: return v;
  }
}

/**
 * Direct per-tick AudioParam update — samples each lane at the current
 * clip-local time and writes the transformed value straight to the node's
 * AudioParam. This is the scrub/playback fallback that makes keyframes
 * audible even if the pre-scheduled WebAudio automation is stale or the
 * AudioContext was suspended during the rack build. Runs after every
 * syncClip transport update (cheap: a few param writes).
 */
function applyDirectLaneValues(
  lanes: Map<string, import("./automation/types").AutomationLane[]> | null,
  live: AppliedEffectLike[] | null,
  nodes: Map<string, AudioNode> | null,
  localMs: number
): void {
  if (!lanes || !live || !nodes) return;
  // Map effectId -> params for requires gating
  const paramsById = new Map<string, Record<string, unknown>>();
  for (const eff of live) paramsById.set(eff.id, (eff.params ?? {}) as Record<string, unknown>);
  for (const [effectId, effectLanes] of lanes) {
    const staticParams = paramsById.get(effectId) ?? {};
    for (const lane of effectLanes) {
      const bindings = getAutomationBindings(
        // Find kind for this effectId
        (live.find((e) => e.id === effectId)?.kind ?? ""),
        lane.paramKey
      );
      if (bindings.length === 0) continue;
      const sampled = sampleLane(lane, localMs);
      for (const b of bindings) {
        if (!bindingRequirementsMet(b.requires as Record<string, unknown>, staticParams)) continue;
        const node = nodes.get(b.node);
        if (!node) continue;
        let param: AudioParam | undefined = (node as unknown as Record<string, unknown>)[b.param] as AudioParam | undefined;
        if (!param || typeof (param as AudioParam).setValueAtTime !== "function") {
          const wp = (node as unknown as { parameters?: Map<string, AudioParam> }).parameters;
          param = wp?.get(b.param);
        }
        if (!param) continue;
        const transformed = applyTransformDirect(sampled, b.transform as string | undefined);
        try {
          // For preview, set value directly — automation ramps already handle
          // interpolation, this keeps scrub in sync.
          param.value = transformed;
        } catch { /* ignore */ }
      }
    }
  }
}

class PreviewAudioMixer {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private entries = new Map<string, ClipEntry>();
  private legacy: HTMLAudioElement | null = null;
  private busy = false;
  private gen = 0;
  /** Trailing-edge timers for param-only rebuilds, keyed by clip id. */
  private paramRebuildTimers = new Map<string, ReturnType<typeof setTimeout>>();

  private clearParamRebuild(clipId: string): void {
    const t = this.paramRebuildTimers.get(clipId);
    if (t) {
      clearTimeout(t);
      this.paramRebuildTimers.delete(clipId);
    }
  }

  setLegacy(el: HTMLAudioElement | null): void {
    this.legacy = el;
  }

  private ensure(): boolean {
    if (typeof AudioContext === "undefined") return false;
    if (!this.ctx) {
      try {
        this.ctx = new AudioContext({ latencyHint: "playback", sampleRate: 48000 });
        this.master = this.ctx.createGain();
        this.master.gain.value = 1;
        this.master.connect(this.ctx.destination);
      } catch {
        this.ctx = null;
        this.master = null;
        return false;
      }
    }
    return true;
  }

  /**
   * Shared-context accessor for UI surfaces that need an AudioContext but do
   * not touch the audio graph (e.g. the Analysis Drawer's snapshot decoder).
   * Never null during normal preview operation.
   */
  getContext(): AudioContext | null {
    return this.ensure() ? this.ctx : null;
  }

  async update(opts: {
    enabled: boolean;
    clips: AnyClip[];
    playheadTime: number;
    isPlaying: boolean;
  }): Promise<void> {
    // Drop overlapping updates rather than replaying stale options. The next
    // normal store/playhead tick performs synchronization, so nothing is lost.
    if (this.busy) return;
    this.busy = true;
    try {
      await this._update(opts);
    } catch {
      // Never let a mixer failure break React render or kill audio.
      if (this.legacy) this.legacy.muted = false;
    } finally {
      this.busy = false;
    }
  }

  private async _update(opts: {
    enabled: boolean;
    clips: AnyClip[];
    playheadTime: number;
    isPlaying: boolean;
  }): Promise<void> {
    if (!opts.enabled) {
      this.teardownAll();
      if (this.legacy) this.legacy.muted = false;
      return;
    }
    if (!this.ensure() || !this.ctx || !this.master) {
      this.teardownAll();
      if (this.legacy) this.legacy.muted = false;
      return;
    }

    // Transport math below runs on the STORE playhead read at tick time, not
    // the render-closure prop — a stale value made transportReason phantom-
    // seek and rewrote el.currentTime (audio restarts while sliders move).
    const playheadTime = livePlayheadMs(opts.playheadTime);

    const inWindow = (c: AnyClip) =>
      playheadTime >= c.display.from && playheadTime < c.display.to;
    // Only OWN clips that actually carry live (production) audio effects.
    // Non-effect clips are left to the native Remotion <Audio> path; we mute
    // that element (volume 0) for the effect clips we drive so we never
    // double-play them. See player/items/audio.tsx.
    const clipHasLive = (c: AnyClip) =>
      (c.appliedEffects ?? []).some(
        (x) => x.enabled !== false && isAudioEffectLive(x.kind)
      );
    const audioClips = opts.clips.filter(
      (c) => c.type === "audio" && inWindow(c) && clipHasLive(c)
    );
    const videoClips = opts.clips.filter(
      (c) =>
        c.type === "video" &&
        inWindow(c) &&
        clipHasLive(c) &&
        // Exclude a video clip whose window is fully covered by an audio clip.
        !audioClips.some(
          (a) => a.display.from === c.display.from && a.display.to === c.display.to
        )
    );
    const active = [...audioClips, ...videoClips];
    const activeIds = new Set(active.map((c) => c.id));

    // Remove stale entries.
    for (const [id, e] of this.entries) {
      if (!activeIds.has(id)) {
        this.clearParamRebuild(id);
        this.removeEntry(e);
        this.entries.delete(id);
      }
    }

    for (const clip of active) {
      await this.syncClip(clip, playheadTime, opts.isPlaying);
    }

    // Mute the legacy cached <audio> element whenever the mixer is actually
    // driving audio, so we never double-play (native + mixed) the same clip.
    const working = [...this.entries.values()].some((e) => e.srcNode !== null);
    if (this.legacy) this.legacy.muted = working;
  }

  private async syncClip(clip: AnyClip, playheadTime: number, isPlaying: boolean): Promise<void> {
    if (!this.ctx || !this.master) return;
    const url = clip.details?.src;
    if (!url) return;

    let e = this.entries.get(clip.id);
    if (!e || e.url !== url) {
      if (e) this.removeEntry(e);
      const el = document.createElement("audio");
      el.src = url;
      el.preload = "auto";
      el.crossOrigin = url.startsWith("http") ? "anonymous" : null;
      el.style.display = "none";
      document.body.appendChild(el);

      let srcNode: MediaElementAudioSourceNode | null = null;
      let dryAnalyser: AnalyserNode | null = null;
      let wetAnalyser: AnalyserNode | null = null;
      let drySplitter: ChannelSplitterNode | null = null;
      let wetSplitter: ChannelSplitterNode | null = null;
      let dryL: AnalyserNode | null = null;
      let dryR: AnalyserNode | null = null;
      let wetL: AnalyserNode | null = null;
      let wetR: AnalyserNode | null = null;
      try {
        srcNode = this.ctx.createMediaElementSource(el);
        srcNode.connect(this.master);
        // Parallel observation taps only. The analyser is wired as a branch
        // off the source/rack output — it is NEVER inserted into the signal
        // path, so it cannot alter or break playback. See getAnalysers().
        dryAnalyser = this.ctx.createAnalyser();
        dryAnalyser.fftSize = 2048;
        dryAnalyser.smoothingTimeConstant = 0.8;
        wetAnalyser = this.ctx.createAnalyser();
        wetAnalyser.fftSize = 2048;
        wetAnalyser.smoothingTimeConstant = 0.8;
        srcNode.connect(dryAnalyser);

        // Stereo-field taps: each splitter's outputs feed dedicated L/R
        // analysers. The splitter input is (re)connected in rebuildRack.
        drySplitter = this.ctx.createChannelSplitter(2);
        wetSplitter = this.ctx.createChannelSplitter(2);
        dryL = this.ctx.createAnalyser(); dryL.fftSize = 2048;
        dryR = this.ctx.createAnalyser(); dryR.fftSize = 2048;
        wetL = this.ctx.createAnalyser(); wetL.fftSize = 2048;
        wetR = this.ctx.createAnalyser(); wetR.fftSize = 2048;
        drySplitter.connect(dryL, 0);
        drySplitter.connect(dryR, 1);
        wetSplitter.connect(wetL, 0);
        wetSplitter.connect(wetR, 1);
      } catch {
        srcNode = null; // element keeps playing natively if capture fails
        dryAnalyser = null;
        wetAnalyser = null;
        drySplitter = null;
        wetSplitter = null;
        dryL = null; dryR = null; wetL = null; wetR = null;
      }
      const onPlay = () => {
        if (this.ctx && this.ctx.state === "suspended") this.ctx.resume().catch(() => undefined);
      };
      el.addEventListener("play", onPlay);

      e = {
        el, srcNode, rack: null, url, sig: "", gen: ++this.gen, lastPlayhead: playheadTime, needsAlign: true,
        dryAnalyser, wetAnalyser, drySplitter, wetSplitter, dryL, dryR, wetL, wetR, telemetry: null,
        lanes: null, liveForLanes: null,
      };
      this.entries.set(clip.id, e);
    }

    const el = e.el;
    const localSec = Math.max(0, (playheadTime - clip.display.from) / 1000);

    // Transport classification FIRST — the re-anchor decision shares it.
    const reason = transportReason({
      elPaused: el.paused,
      isPlaying,
      playheadTime,
      lastPlayhead: e.lastPlayhead,
    });

    // Recompile only when the live-effect signature changed. The signature
    // includes automation lanes (contract §4): a keyframe edit on an effect
    // param must rebuild the rack exactly like a static param edit.
    const rawLive = (clip.appliedEffects ?? []).filter(
      (x) => x.enabled !== false && isAudioEffectLive(x.kind)
    );
    const live = getEffectiveLive(clip, rawLive);
    const kfVersion = getKeyframesVersion();
    // Signature must include the EFFECTIVE live set (sibling fallback) so a
    // param edit on a sibling video's audio effect still bumps the audio clip's sig.
    const sig = live.map((x) => `${x.kind}:${x.id}:${JSON.stringify(x.params)}`).join("|")
      + `#kf${kfVersion}`;
    // P8 fix (audible keyframes): lanes are anchored to ctx.currentTime at
    // rack build, and the ctx clock keeps running while the element is
    // paused — play/resume/seek invalidate the anchor. Rebuild the rack
    // (re-scheduling lanes from the current anchor point) on every transport
    // transition, but ONLY when effect-param keyframes exist so static-rack
    // playback never pays a rebuild on pause/play.
    const kfClip = getEffectiveKfTracks(clip);
    const kfHas = clipHasEffectKeyframes(kfClip);
    // Also re-anchor on ANY paused playhead movement when effect
    // keyframes exist — even a 1px scrub (< SEEK_THRESHOLD_MS) must update
    // the AudioParam timeline, otherwise "panel shows 0→max but audio stays
    // at max" (the rack stays stuck at the previous anchor, e.g. built at
    // t=end with value=max and then scrubbed to t=0 still stays at max).
    const isSeekWhilePaused =
      !isPlaying && e.lastPlayhead != null && playheadTime !== e.lastPlayhead;
    const needsReanchor = (reason !== null || isSeekWhilePaused) && kfHas;
    if (sig !== e.sig || needsReanchor) {
      if (needsReanchor) {
        // Transport transition with keyframes: re-anchor NOW (and cancel any
        // pending param debounce — the rebuild below supersedes it).
        this.clearParamRebuild(clip.id);
        e.sig = sig;
        e.gen = ++this.gen;
        await this.rebuildRack(e, live, e.gen, clip, playheadTime);
      } else if (el.paused || !isPlaying) {
        // Paused: rebuild immediately (the user hears nothing until play;
        // instant feedback beats a debounce here).
        this.clearParamRebuild(clip.id);
        e.sig = sig;
        e.gen = ++this.gen;
        await this.rebuildRack(e, live, e.gen, clip, playheadTime);
      } else {
        // PLAYING + param-only change (slider drag): debounce the rebuild so
        // a drag rebuilds once ~120ms after the last tick instead of 10-20×/s.
        // Each rebuild previously tore the source node down and awaited a
        // fresh compile mid-playback — the audible gap + restart + overlap the
        // limiter bug reported. The pending flag keeps the logic honest if a
        // transport transition lands inside the debounce window (handled above
        // via needsReanchor) and by clearParamRebuild on entry removal.
        this.clearParamRebuild(clip.id);
        e.sig = sig; // adopt now so we don't re-arm every 10Hz tick
        const clipId = clip.id;
        const timer = setTimeout(() => {
          this.paramRebuildTimers.delete(clipId);
          const entry = this.entries.get(clipId);
          if (!entry || entry !== e) return;
          entry.gen = ++this.gen;
          // Use live playhead at fire time, not the stale captured value,
          // so the AudioParam anchor matches the actual playhead when the
          // debounced rebuild finally runs (otherwise keyframe ramps are
          // offset and can appear stuck at the old value).
          const freshPlayhead = livePlayheadMs(playheadTime);
          void this.rebuildRack(entry, live, entry.gen, clip, freshPlayhead);
        }, PARAM_REBUILD_DEBOUNCE_MS);
        this.paramRebuildTimers.set(clipId, timer);
      }
    }

    // Direct per-tick AudioParam sample — makes BOTH scrub and playback
    // audible immediately, independent of scheduled automation. This is the
    // robust fallback: even if the pre-scheduled WebAudio automation is
    // stale (ctx was suspended at build, anchor drift), the sampled value
    // at the current playhead is always correct. Cheap: a few param writes
    // per tick at ~10 Hz.
    if (e.rack && e.lanes && e.liveForLanes) {
      const localMs = Math.max(0, playheadTime - clip.display.from);
      if (this.ctx && this.ctx.state === "suspended") {
        this.ctx.resume().catch(() => undefined);
      }
      applyDirectLaneValues(e.lanes, e.liveForLanes, e.rack.nodes, localMs);
    } else if (this.ctx && this.ctx.state === "suspended" && isPlaying) {
      this.ctx.resume().catch(() => undefined);
    }
    // One-shot document gesture unlock for autoplay policy (browser requires
    // user gesture to start AudioContext). After first unlock, context stays running.
    if (this.ctx && this.ctx.state === "suspended" && !__unlockArmed) {
      __unlockArmed = true;
      const unlock = () => {
        this.ctx?.resume().catch(() => undefined);
        __unlockArmed = false;
        document.removeEventListener("click", unlock);
        document.removeEventListener("keydown", unlock);
      };
      document.addEventListener("click", unlock, { once: true });
      document.addEventListener("keydown", unlock, { once: true });
    }

    // Transport sync. The element is a real-time media clock; we must NOT
    // fight it by re-writing currentTime every frame. Align at PLAY START
    // (guarantees scrub-then-play and resume start exactly at the playhead)
    // and on a GENUINE playhead discontinuity (seek, > SEEK_THRESHOLD_MS);
    // otherwise let it free-run. Re-scrubbing a playing element every update
    // (the old 0.4-ms-unit threshold) is what caused the repeating-audio loop.
    try {
      if (el.paused) {
        if (isPlaying) {
          try { el.currentTime = localSec; } catch { /* ignore */ }
          __mixerSeekCount++;
          console.log(
            `[audio-mixer][diag] currentTime= (#${__mixerSeekCount}) reason=${reason} t=${localSec.toFixed(3)}`
          );
          el.play().catch(() => undefined);
          e.needsAlign = false;
        }
      } else {
        if (!isPlaying) {
          el.pause();
        } else if (reason === "seek") {
          try { el.currentTime = localSec; } catch { /* ignore */ }
          __mixerSeekCount++;
          console.log(
            `[audio-mixer][diag] currentTime= (#${__mixerSeekCount}) reason=${reason} t=${localSec.toFixed(3)}`
          );
          e.needsAlign = false;
        }
        // Normal playback: free-run. Do NOT touch currentTime.
      }
    } catch { /* ignore */ }
    e.lastPlayhead = playheadTime;
  }

  private async rebuildRack(
    e: ClipEntry,
    live: AppliedEffectLike[],
    gen: number,
    clip?: AnyClip,
    playheadTime?: number
  ): Promise<void> {
    if (!this.ctx || !this.master) return;
    const prev = e.rack;

    // Orphan-track handling: lanes live under keyframesByClip[clipId], keyed
    // `effect.{effectId}.{param}`. When the clip has NO effect tracks but a
    // sibling clip (video↔audio split share the same asset) does, keyframe
    // edits would previously land on the sibling and the audio stayed static
    // while the panel animated. We now AUTO-HEAL by using the sibling's tracks
    // so the audio is audible; a one-shot warning is still emitted for QA.
    const kfTracksPrimary = clip ? getKeyframesDirect()[clip.id] : undefined;
    let kfTracksForWarning = kfTracksPrimary;
    if (clip && !clipHasEffectKeyframes(kfTracksPrimary) && !orphanKfWarned.has(clip.id)) {
      const kfs = getKeyframesDirect();
      for (const [otherId, other] of Object.entries(kfs)) {
        if (otherId === clip.id) continue;
        if (!clipHasEffectKeyframes(other)) continue;
        const otherClip = (engineStore.getState() as { clips?: Record<string, { details?: { src?: string } }> })
          .clips?.[otherId];
        if (otherClip?.details?.src && otherClip.details.src === clip.details?.src) {
          console.warn(
            `[audio-automation] keyframes for clip ${clip.id} live under sibling ` +
            `${otherId} (same src) — auto-healed to audible`
          );
          orphanKfWarned.add(clip.id);
          break;
        }
      }
    }

    // ── BUILD phase ─────────────────────────────────────────────────────────
    // The previous order disconnected srcNode FIRST and awaited the compile in
    // silence: every slider tick produced an audible gap, and the busy-guard
    // drop window that followed tripped the 250ms seek threshold (phantom
    // seek → el.currentTime rewrite → "audio restarts from the beginning",
    // plus a legacy-element unmute window = overlap). We now compile the
    // replacement FIRST while the live rack keeps playing, then swap in one
    // synchronous pass. Audio never gaps; a failed compile keeps the old rack.

    if (live.length === 0) {
      // No live effects → go dry. Synchronous swap, safe inline.
      try { e.srcNode?.disconnect(); } catch { /* ignore */ }
      // srcNode.disconnect() drops the dry tap too — re-establish it.
      if (e.srcNode && e.dryAnalyser) {
        try { e.srcNode.connect(e.dryAnalyser); } catch { /* ignore */ }
        if (e.drySplitter) {
          try { e.srcNode.connect(e.drySplitter); } catch { /* ignore */ }
        }
      }
      if (prev) {
        try { prev.output.disconnect(); } catch { /* ignore */ }
        try { prev.input.disconnect(); } catch { /* ignore */ }
        try { prev.dispose(); } catch { /* ignore */ }
      }
      this.disconnectTelemetry(e.telemetry);
      e.telemetry = null;
      e.rack = null;
      e.lanes = null;
      e.liveForLanes = null;
      // No rack → processed == dry, so tap the source for wet too.
      if (e.srcNode) {
        try { e.srcNode.connect(this.master); } catch { /* ignore */ }
        if (e.wetAnalyser) {
          try { e.srcNode.connect(e.wetAnalyser); } catch { /* ignore */ }
        }
        if (e.wetSplitter) {
          try { e.srcNode.connect(e.wetSplitter); } catch { /* ignore */ }
        }
      }
      return;
    }

    let fx: ClipEffectsResult | null = null;
    let lanesByEffectId: Map<string, import("./automation/types").AutomationLane[]> | null = null;
    try {
      // Resolve automation lanes from the shared keyframe store (contract §4).
      // Only effect params that the registry marks animatable+boundable are
      // resolved; everything else stays static.
      const clipStartMs = clip?.display?.from ?? 0;
      const anchorLocalMs = Math.max(0, (playheadTime ?? clipStartMs) - clipStartMs);
      const effectiveTracks = clip ? getEffectiveKfTracks(clip) : undefined;
      lanesByEffectId = resolveClipLanes(
        effectiveTracks as any,
        new Map(
          live.map((x) => [x.id, getAnimatableAutomationParams(x.kind)] as const)
        ),
        new Map(live.map((x) => [x.id, x.params ?? {}] as const))
      );
      // Measurement-driven effects (Normalize / Loudness Normalize): Phase 3
      // parity fix — cached per-URL decode + measurement (source-measure.ts),
      // injected into the per-compile params copy; engine state untouched.
      let measuredSource: SourceMeasurements | undefined;
      if (needsSourceMeasurement(live)) {
        const url = clip?.details?.src;
        if (url) {
          measuredSource = await measureSource(this.ctx, url);
        }
      }
      fx = await compileClipEffects(this.ctx, live, {
        includeTelemetry: true,
        lanesByEffectId,
        clipStartMs,
        anchorLocalMs,
        scheduling: "preview",
        measuredSource,
      });
    } catch {
      fx = null; // compile failed — keep the current rack, never tear down
    }

    // A newer compile landed while we awaited: dispose OUR result only. The
    // live graph (previous rack) is untouched, so audio never gaps.
    if (fx && gen !== e.gen) {
      if (fx.chain) {
        try { fx.chain.output.disconnect(); } catch { /* ignore */ }
        try { fx.chain.input.disconnect(); } catch { /* ignore */ }
        try { fx.chain.dispose(); } catch { /* ignore */ }
      }
      return;
    }
    if (!fx) return;

    // Persist lanes for per-tick direct sample (scrub/moves without rebuild)
    e.lanes = lanesByEffectId;
    e.liveForLanes = live;

    // ── SWAP phase — the replacement is ready; rewire in one synchronous pass.
    try { e.srcNode?.disconnect(); } catch { /* ignore */ }
    // srcNode.disconnect() drops the dry tap too — re-establish it.
    if (e.srcNode && e.dryAnalyser) {
      try { e.srcNode.connect(e.dryAnalyser); } catch { /* ignore */ }
      if (e.drySplitter) {
        try { e.srcNode.connect(e.drySplitter); } catch { /* ignore */ }
      }
    }
    if (prev) {
      try { prev.output.disconnect(); } catch { /* ignore */ }
      try { prev.input.disconnect(); } catch { /* ignore */ }
      try { prev.dispose(); } catch { /* ignore */ }
    }
    this.disconnectTelemetry(e.telemetry);
    e.telemetry = fx.telemetry ?? null;
    e.rack = fx.chain;
    if (fx.chain && e.srcNode) {
      try { e.srcNode.connect(fx.chain.input); } catch { /* ignore */ }
      try { fx.chain.output.connect(this.master); } catch { /* ignore */ }
      // Parallel wet tap off the rack output.
      if (e.wetAnalyser) {
        try { fx.chain.output.connect(e.wetAnalyser); } catch { /* ignore */ }
      }
      // Stereo-field tap off the (post-rack) wet signal.
      if (e.wetSplitter) {
        try { fx.chain.output.connect(e.wetSplitter); } catch { /* ignore */ }
      }
    } else if (e.srcNode) {
      try { e.srcNode.connect(this.master); } catch { /* ignore */ }
    }
    for (const err of fx.errors) {
      console.warn(`[audio-preview] effect "${err.kind}" skipped: ${err.message}`);
    }
  }

  private disconnectTelemetry(t: ClipEntry["telemetry"]): void {
    if (!t) return;
    for (const taps of t.values()) {
      if (taps.input) {
        try { taps.input.disconnect(); } catch { /* ignore */ }
      }
      if (taps.output) {
        try { taps.output.disconnect(); } catch { /* ignore */ }
      }
    }
  }

  private removeEntry(e: ClipEntry): void {
    try { e.el.pause(); } catch { /* ignore */ }
    if (e.srcNode) {
      try { e.srcNode.disconnect(); } catch { /* ignore */ }
    }
    if (e.dryAnalyser) {
      try { e.dryAnalyser.disconnect(); } catch { /* ignore */ }
    }
    if (e.wetAnalyser) {
      try { e.wetAnalyser.disconnect(); } catch { /* ignore */ }
    }
    if (e.drySplitter) {
      try { e.drySplitter.disconnect(); } catch { /* ignore */ }
    }
    if (e.wetSplitter) {
      try { e.wetSplitter.disconnect(); } catch { /* ignore */ }
    }
    if (e.dryL) {
      try { e.dryL.disconnect(); } catch { /* ignore */ }
    }
    if (e.dryR) {
      try { e.dryR.disconnect(); } catch { /* ignore */ }
    }
    if (e.wetL) {
      try { e.wetL.disconnect(); } catch { /* ignore */ }
    }
    if (e.wetR) {
      try { e.wetR.disconnect(); } catch { /* ignore */ }
    }
    this.disconnectTelemetry(e.telemetry);
    e.telemetry = null;
    if (e.rack) {
      try { e.rack.output.disconnect(); } catch { /* ignore */ }
      try { e.rack.input.disconnect(); } catch { /* ignore */ }
      try { e.rack.dispose(); } catch { /* ignore */ }
    }
    if (e.el.parentNode) e.el.parentNode.removeChild(e.el);
  }

  /**
   * Passive, read-only access to the live dry/wet observation taps for a clip.
   * Returns null when the mixer has no active entry for that clip (e.g. the
   * clip is not currently under the playhead, or carries no live audio
   * effects). Callers MUST treat this as observation only — never connect,
   * play, pause, set currentTime, or mutate anything through it. The graph
   * must be incapable of influencing playback.
   */
   getAnalysers(clipId: string): AnalysisTaps | null {
     const e = this.entries.get(clipId);
     if (!e) return null;
     return {
       dry: e.dryAnalyser,
       wet: e.wetAnalyser,
       dryL: e.dryL,
       dryR: e.dryR,
       wetL: e.wetL,
       wetR: e.wetR,
     };
   }

   /**
    * Read-only access to the per-effect telemetry taps (the input and output of
    * a single effect's own sub-graph) for a clip. This isolates the effect from
    * the rest of the rack, so gain/dynamics measurement at this boundary reflects
    * what THAT effect did — not the cumulative rack. Returns null if the clip or
    * effect has no telemetry taps. Observation only.
    */
   getEffectTelemetry(clipId: string, effectId: string): EffectTelemetryTaps | null {
     const e = this.entries.get(clipId);
     if (!e || !e.telemetry) return null;
     const t = e.telemetry.get(effectId);
     if (!t) return null;
     return { input: t.input, output: t.output };
   }

  private teardownAll(): void {
    for (const id of [...this.paramRebuildTimers.keys()]) this.clearParamRebuild(id);
    for (const [, e] of this.entries) this.removeEntry(e);
    this.entries.clear();
  }
}

export const previewAudioMixer = new PreviewAudioMixer();
