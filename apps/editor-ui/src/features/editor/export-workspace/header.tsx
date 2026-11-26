/**
 * export-workspace/header.tsx — application chrome for the export route.
 *
 * Window controls are real native window commands, not decoration: off-shell
 * they are disabled with a reason. All other settings live in the workspace.
 */

"use client";

import { Minus, Square, X } from "lucide-react";
import { LogoIcons } from "@/components/shared/logos";
import { invokeNative } from "../bridge/native-event-bridge";

function windowCommand(command: string): void {
  void invokeNative(command, { label: "main" });
}

export function ExportHeader({ native }: { native: boolean }) {
  const reason = native ? undefined : "Window controls require the native desktop shell.";
  return (
    <header className="flex h-20 shrink-0 items-center border-b border-[#2A2A32] bg-[#0D0D11] pl-7 pr-3">
      <LogoIcons.editor className="h-6 w-6 shrink-0 text-[#D8D6E2]" />
      <span className="ml-3 text-[19px] font-medium tracking-[-0.01em] text-[#EDECF2]">
        Octavius Studio
      </span>
      <span className="mx-6 h-7 w-px shrink-0 bg-[#3A3A44]" />
      <span className="text-[26px] font-semibold tracking-[-0.03em] text-[#F6F5FA]">Export</span>
      <div className="ml-auto flex items-center">
        <button
          type="button"
          aria-label="Minimize window"
          title={reason ?? "Minimize window"}
          disabled={!native}
          className="flex h-9 w-11 items-center justify-center text-[#A5A3AE] hover:bg-[#1E1E26] hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
          onClick={() => windowCommand("plugin:window|minimize")}
        >
          <Minus className="h-4 w-4" />
        </button>
        <button
          type="button"
          aria-label="Maximize window"
          title={reason ?? "Toggle maximize"}
          disabled={!native}
          className="flex h-9 w-11 items-center justify-center text-[#A5A3AE] hover:bg-[#1E1E26] hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
          onClick={() => windowCommand("plugin:window|toggle_maximize")}
        >
          <Square className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          aria-label="Close window"
          title={reason ?? "Close window"}
          disabled={!native}
          className="flex h-9 w-11 items-center justify-center text-[#A5A3AE] hover:bg-[#3A2226] hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
          onClick={() => windowCommand("plugin:window|close")}
        >
          <X className="h-4 w-4" />
        </button>
      </div>
    </header>
  );
}
