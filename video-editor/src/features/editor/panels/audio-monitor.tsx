import React from "react";
import { AudioScope } from "./audio-scope";

interface AudioMonitorProps {
  clipId?: string | null;
  clipName?: string;
}

/**
 * Compact, inline real-time audio monitor for the Effect Controls panel. It
 * reflects exactly what the mixer is doing to the clip as you drag sliders,
 * driven by the shared dry/wet analyser taps. No controls, no playback side
 * effects — purely observational.
 */
const AudioMonitor: React.FC<AudioMonitorProps> = ({ clipId, clipName }) => {
  return (
    <div className="rounded-md border border-border bg-muted/30 overflow-hidden">
      <div className="flex items-center justify-between px-2 py-1 text-[10px] text-muted-foreground">
        <span className="font-medium tracking-wide">Audio Monitor</span>
        <span className="flex items-center gap-2">
          <span className="inline-flex items-center gap-1">
            <span className="inline-block w-2 h-2 rounded-full" style={{ background: "rgba(148,163,184,0.7)" }} />
            Dry
          </span>
          <span className="inline-flex items-center gap-1">
            <span className="inline-block w-2 h-2 rounded-full" style={{ background: "rgba(34,211,238,0.9)" }} />
            Wet
          </span>
        </span>
      </div>
      <div style={{ height: 64 }} className="border-t border-border">
        {clipId ? (
          <AudioScope clipId={clipId} mode="spectrum" showDry showWet filled={false} />
        ) : (
          <div className="h-full flex items-center justify-center text-[10px] text-muted-foreground/70">
            {clipName ? "Select a clip with live audio effects" : "No clip under playhead"}
          </div>
        )}
      </div>
    </div>
  );
};

export default AudioMonitor;
