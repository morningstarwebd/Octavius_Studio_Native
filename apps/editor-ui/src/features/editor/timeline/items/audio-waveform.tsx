/**
 * timeline/items/audio-waveform.tsx
 *
 * Renders a smooth sine wave from audio amplitude data.
 * Each sample is drawn as a sine wave cycle whose amplitude scales with
 * the audio volume at that point — the classic audio waveform look.
 *
 * Sample density: 2 samples per pixel.
 * Rendering: single smooth path through sine wave peaks, stroke-only.
 */

"use client";

import { useState, useEffect, useMemo, memo } from "react";
import {
  getAudioData,
  getWaveformPortion,
  AudioData,
} from "@remotion/media-utils";
import { useEngineSelector } from "../../engine/engine-provider";
import { isNativeShell } from "../../bridge/native-event-bridge";
import {
  nativeWaveformClient,
  NativeWaveformPeaks,
} from "../../bridge/native-waveform-client";

const MIN_SAMPLES = 32;
const MAX_SAMPLES = 800;
const POINTS_PER_CYCLE = 4;

class WaveformLruCache {
  private readonly maxEntries = 256;
  private readonly maxBytes = 64 * 1024 * 1024;
  private currentBytes = 0;
  private readonly map = new Map<string, { data: AudioData; bytes: number }>();

  get(key: string): AudioData | undefined {
    const entry = this.map.get(key);
    if (!entry) return undefined;
    this.map.delete(key);
    this.map.set(key, entry);
    return entry.data;
  }

  set(key: string, data: AudioData): void {
    if (this.map.has(key)) {
      this.currentBytes -= this.map.get(key)!.bytes;
      this.map.delete(key);
    }
    let bytes = 1024;
    if (data?.channelWaveforms) {
      for (const ch of data.channelWaveforms) {
        if (ch?.byteLength) bytes += ch.byteLength;
      }
    }
    while (
      (this.map.size >= this.maxEntries || this.currentBytes + bytes > this.maxBytes) &&
      this.map.size > 0
    ) {
      const oldestKey = this.map.keys().next().value;
      if (oldestKey !== undefined) {
        this.currentBytes -= this.map.get(oldestKey)!.bytes;
        this.map.delete(oldestKey);
      }
    }
    this.map.set(key, { data, bytes });
    this.currentBytes += bytes;
  }
}

const audioDataCache = new WaveformLruCache();
const loadingPromises = new Map<string, Promise<AudioData | null>>();

function loadAudioData(src: string): Promise<AudioData | null> {
  const cached = audioDataCache.get(src);
  if (cached) return Promise.resolve(cached);

  const existing = loadingPromises.get(src);
  if (existing) return existing;

  const p = getAudioData(src)
    .then((data) => {
      audioDataCache.set(src, data);
      return data;
    })
    .catch((err) => {
      console.warn("[AudioWaveform] failed to load audio data:", src, err);
      return null;
    })
    .finally(() => {
      loadingPromises.delete(src);
    });

  loadingPromises.set(src, p);
  return p;
}

/** One drawable column. Native peaks are min/max; the web fallback only has
 * a mean |amplitude|, which it promotes into a symmetric min/max pair. */
interface WaveformBucket {
  min: number;
  max: number;
  peak: number;
  rms: number;
}

/** Bounded cache of native envelopes, keyed by asset + window + resolution.
 * Generated asynchronously in Rust; a zoom/scroll window is a few KiB. */
const nativePeaksCache = new Map<string, NativeWaveformPeaks>();
const NATIVE_PEAKS_CACHE_MAX = 128;
const nativePeaksLoading = new Map<string, Promise<NativeWaveformPeaks | null>>();

function loadNativeWaveformPeaks(
  nativePath: string,
  startSec: number,
  durationSec: number,
  buckets: number,
  assetId: string | undefined,
): Promise<NativeWaveformPeaks | null> {
  const key = `${nativePath}|${startSec.toFixed(3)}|${durationSec.toFixed(3)}|${buckets}`;
  const cached = nativePeaksCache.get(key);
  if (cached) return Promise.resolve(cached);

  const existing = nativePeaksLoading.get(key);
  if (existing) return existing;

  const p = nativeWaveformClient
    .readWaveformPeaks({
      nativePath,
      startSec,
      durationSec,
      buckets,
      ...(assetId ? { assetId } : {}),
    })
    .then((view) => {
      if (view) {
        if (nativePeaksCache.size >= NATIVE_PEAKS_CACHE_MAX) {
          const oldest = nativePeaksCache.keys().next().value;
          if (oldest !== undefined) nativePeaksCache.delete(oldest);
        }
        nativePeaksCache.set(key, view);
      }
      return view;
    })
    .catch((err) => {
      console.warn(
        "[AudioWaveform] failed to read native waveform peaks:",
        nativePath,
        err,
      );
      return null;
    })
    .finally(() => {
      nativePeaksLoading.delete(key);
    });

  nativePeaksLoading.set(key, p);
  return p;
}

/** Web fallback: Remotion yields mean |amplitude| per block, not min/max. */
function webEnvelope(
  data: AudioData | null,
  startSec: number,
  durationSec: number,
  buckets: number,
): WaveformBucket[] {
  if (!data?.channelWaveforms?.[0] || durationSec <= 0 || buckets <= 0) return [];
  try {
    const rawSamples = getWaveformPortion({
      audioData: data,
      startTimeInSeconds: startSec,
      durationInSeconds: durationSec,
      numberOfSamples: buckets,
      normalize: false,
    });
    let max = 0;
    for (const s of rawSamples) {
      const a = Math.abs(s.amplitude || 0);
      if (a > max) max = a;
    }
    const mult = max > 0 ? 1 / max : 0;
    return rawSamples.map((s) => {
      const a = Math.abs(s.amplitude || 0) * mult;
      return { min: -a, max: a, peak: a, rms: a };
    });
  } catch (err) {
    console.warn("[AudioWaveform] waveform portion calculation failed:", err);
    return [];
  }
}

interface AudioWaveformProps {
  clipId: string;
  width: number;
  height: number;
}

const AudioWaveform = memo(function AudioWaveform({
  clipId,
  width,
  height,
}: AudioWaveformProps) {
  const clip = useEngineSelector((s) => s.clips[clipId]);
  const [envelope, setEnvelope] = useState<WaveformBucket[]>([]);

  const src = (clip?.details?.src as string) || "";
  const nativePath = (clip?.details?.nativePath as string) || "";
  const assetId = (clip?.assetId as string) || undefined;
  const trimStartSec = (clip?.trim.from ?? 0) / 1000;
  const displayDurationSec =
    ((clip?.display.to ?? 0) - (clip?.display.from ?? 0)) / 1000;
  const bucketCount = Math.min(
    MAX_SAMPLES,
    Math.max(MIN_SAMPLES, Math.floor(width || 0)),
  );

  useEffect(() => {
    let cancelled = false;
    // Native authority first: Rust decodes the stored file once, caches a
    // fine envelope, and returns only this window's peaks. The asset-protocol
    // `src` for the same file may 403, so it is only a fallback.
    if (nativePath && isNativeShell()) {
      loadNativeWaveformPeaks(
        nativePath,
        trimStartSec,
        displayDurationSec,
        bucketCount,
        assetId,
      ).then((peaks) => {
        if (cancelled) return;
        if (peaks?.level?.buckets?.length) {
          setEnvelope(peaks.level.buckets);
          return;
        }
        if (!src) {
          setEnvelope([]);
          return;
        }
        loadAudioData(src).then((data) => {
          if (!cancelled) {
            setEnvelope(webEnvelope(data, trimStartSec, displayDurationSec, bucketCount));
          }
        });
      });
      return () => {
        cancelled = true;
      };
    }
    if (!src) {
      setEnvelope([]);
      return;
    }
    loadAudioData(src).then((data) => {
      if (!cancelled) {
        setEnvelope(webEnvelope(data, trimStartSec, displayDurationSec, bucketCount));
      }
    });
    return () => {
      cancelled = true;
    };
  }, [nativePath, src, assetId, trimStartSec, displayDurationSec, bucketCount]);

  const samples = useMemo(() => {
    if (!clip || width <= 0 || envelope.length === 0) return [];
    let max = 0;
    for (const bucket of envelope) {
      const peak = bucket.peak || Math.max(Math.abs(bucket.min), Math.abs(bucket.max));
      if (peak > max) max = peak;
    }
    const mult = max > 0 ? 1 / max : 0;
    return envelope.map((bucket, index) => ({
      index,
      amplitude:
        (bucket.peak || Math.max(Math.abs(bucket.min), Math.abs(bucket.max))) * mult,
    }));
  }, [envelope, clip, width]);

  const maxH = height * 0.42;
  const cy = height / 2;

  // Build a single smooth path: each sample becomes a sine wave cycle.
  // Memoized — the O(samples×POINTS_PER_CYCLE×4) bezier build must not
  // rerun on every parent render.
  const d = useMemo(() => {
    if (samples.length === 0) return "";
    const sampleWidth = width / samples.length;
    const pts: [number, number][] = [];
    for (let i = 0; i < samples.length; i++) {
      const amp = Math.max(0.5, (samples[i].amplitude || 0) * maxH);
      const x0 = i * sampleWidth;
      for (let j = 0; j < POINTS_PER_CYCLE; j++) {
        const t = j / POINTS_PER_CYCLE;
        const x = x0 + t * sampleWidth;
        const y = cy + Math.sin(t * Math.PI * 2) * amp;
        pts.push([x, y]);
      }
    }
    // Catmull-Rom to cubic bezier for smooth curves between sine peaks
    let path = `M${pts[0][0]},${pts[0][1]}`;
    for (let i = 0; i < pts.length - 1; i++) {
      const p0 = pts[Math.max(0, i - 1)];
      const p1 = pts[i];
      const p2 = pts[i + 1];
      const p3 = pts[Math.min(pts.length - 1, i + 2)];
      const cp1x = p1[0] + (p2[0] - p0[0]) / 6;
      const cp1y = p1[1] + (p2[1] - p0[1]) / 6;
      const cp2x = p2[0] - (p3[0] - p1[0]) / 6;
      const cp2y = p2[1] - (p3[1] - p1[1]) / 6;
      path += ` C${cp1x},${cp1y} ${cp2x},${cp2y} ${p2[0]},${p2[1]}`;
    }
    return path;
  }, [samples, width, maxH, cy]);

  if (samples.length === 0) return null;

  return (
    <svg
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      className="absolute inset-0 pointer-events-none"
      preserveAspectRatio="none"
    >
      <path
        d={d}
        fill="none"
        stroke="rgba(169, 188, 207, 0.8)"
        strokeWidth="1"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
});

export default AudioWaveform;
