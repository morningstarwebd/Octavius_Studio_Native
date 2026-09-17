import type { IAudio } from "@/features/editor/types";
import { BaseSequence, SequenceItemOptions } from "../base-sequence";
import { Audio as RemotionAudio } from "remotion";
import { engineStore } from "../../engine/engine-core";
import { isAudioEffectLive } from "../../data/audio-effects";

export default function Audio({
  item,
  options
}: {
  item: IAudio;
  options: SequenceItemOptions;
}) {
  const { fps, mutedTrackIds, owningTrackId } = options;
  const { details } = item;

  // Disabled clips render no audio. IMPORTANT: do NOT early-return here —
  // BaseSequence is invoked as a plain function below, so its hooks
  // (useTransformOverrides / useMemo) are part of THIS component's hook list.
  // Returning before that call would drop hooks between renders and crash
  // with "Rendered fewer hooks than expected" on enable/disable toggles.
  // Instead we simply omit the <RemotionAudio> child.

  // When this clip carries live (production) audio effects, the authoritative
  // preview path is the WebAudio effect graph owned by previewAudioMixer. We
  // keep the native Remotion <Audio> element mounted (so transport/timeline
  // stays correct) but mute it; the mixer plays the processed audio. This
  // avoids double-play / echo while guaranteeing audio never fully disappears.
  const liveEffects = (engineStore.getState().clips?.[item.id]?.appliedEffects ?? [])
    .filter((e: any) => e.enabled !== false && isAudioEffectLive(e.kind));
  const drivenByMixer = liveEffects.length > 0;

  const playbackRate = ((details as any).playbackRate || 1) as number;
  const timeRemap = (details as any).timeRemap as number;
  const effectivePlaybackRate = Math.max(0.0625, timeRemap ? (timeRemap / 100) * playbackRate : playbackRate);
  const isTrackMuted = owningTrackId && mutedTrackIds?.has(owningTrackId);
  // details.volume is percent 0–200 (100 = unity — the ONE shared volume
  // parameter, see setVolume in engine/commands.ts). Remotion's <Audio
  // volume> expects a gain, so convert; boost up to 200% is allowed.
  const baseVolume = Math.max(0, Math.min(2, Number(details.volume ?? 100) / 100));
  const effectiveVolume = isTrackMuted || drivenByMixer ? 0 : baseVolume;

  const children = details.enabled === false ? null : (
    <RemotionAudio
      startFrom={((item.trim?.from ?? 0) / 1000) * fps}
      endAt={((item.trim?.to ?? 0) / 1000) * fps || 1 / fps}
      playbackRate={effectivePlaybackRate}
      src={details.src as string}
      volume={effectiveVolume}
    />
  );
  return BaseSequence({ item, options, children });
}
