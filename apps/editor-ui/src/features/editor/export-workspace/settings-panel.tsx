/**
 * export-workspace/settings-panel.tsx — right-hand settings column and tabs.
 */

"use client";

import { useState } from "react";
import { AlertTriangle } from "lucide-react";
import { AudioPanel } from "./audio-panel";
import { ColorPanel } from "./color-panel";
import { RenderingSection } from "./rendering-section";
import { VideoPanel } from "./video-panel";
import type { WorkspaceController } from "./use-export-workspace";

type Tab = "Video" | "Audio" | "Color" | "Advanced";
const TABS: readonly Tab[] = ["Video", "Audio", "Color", "Advanced"];

export function SettingsPanel({ controller }: { controller: WorkspaceController }) {
  const [tab, setTab] = useState<Tab>("Video");
  return (
    <section className="flex h-full min-w-0 flex-1 flex-col bg-[#101014]">
      <div className="flex h-12 shrink-0 items-stretch border-b border-[#2A2A32] px-5">
        {TABS.map((item) => {
          const active = item === tab;
          return (
            <button
              key={item}
              type="button"
              role="tab"
              aria-selected={active}
              className={`relative mr-7 px-0.5 text-[13px] transition-colors ${
                active ? "font-medium text-[#F2F1F6]" : "text-[#A5A3AE] hover:text-[#DAD9E1]"
              }`}
              onClick={() => setTab(item)}
            >
              {item}
              {active ? <span className="absolute inset-x-0 bottom-0 h-[2px] bg-[#A78BFA]" /> : null}
            </button>
          );
        })}
      </div>
      {controller.error ? (
        <div className="flex items-start gap-2 border-b border-[#3A2B30] bg-[#24191D] px-5 py-2 text-[11px] leading-4 text-[#F0BFC1]">
          <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          <span>{controller.error}</span>
        </div>
      ) : null}
      <div role="tabpanel" className="min-h-0 flex-1 overflow-y-auto">
        {tab === "Video" ? (
          <div>
            <VideoPanel controller={controller} />
            <RenderingSection controller={controller} />
          </div>
        ) : null}
        {tab === "Audio" ? <AudioPanel controller={controller} /> : null}
        {tab === "Color" ? <ColorPanel controller={controller} /> : null}
        {tab === "Advanced" ? <RenderingSection controller={controller} /> : null}
      </div>
    </section>
  );
}
