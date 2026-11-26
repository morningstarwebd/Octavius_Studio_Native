/**
 * app/export/page.tsx — full-page professional export workspace.
 *
 * The layout mirrors the studio reference: 80px chrome, a three-column
 * workspace with 1px dividers, and a 104px action bar. Every setting is bound
 * to the canonical ExportConfiguration through `useExportWorkspace`.
 */

"use client";

import { BottomBar } from "@/features/editor/export-workspace/bottom-bar";
import { ExportHeader } from "@/features/editor/export-workspace/header";
import { PreviewPanel } from "@/features/editor/export-workspace/preview-panel";
import { PresetsPanel } from "@/features/editor/export-workspace/presets-panel";
import { QueuePanel } from "@/features/editor/export-workspace/queue-panel";
import { SettingsPanel } from "@/features/editor/export-workspace/settings-panel";
import { useExportWorkspace } from "@/features/editor/export-workspace/use-export-workspace";

export default function ExportPage() {
  const controller = useExportWorkspace();
  return (
    <main className="flex h-screen w-screen flex-col overflow-hidden bg-[#101014] text-[#E6E6EC]">
      <ExportHeader native={controller.native} />
      <div className="flex min-h-0 flex-1">
        <PresetsPanel controller={controller} />
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="relative flex min-h-0 flex-1">
            <PreviewPanel controller={controller} />
            <SettingsPanel controller={controller} />
            <QueuePanel controller={controller} />
          </div>
          <BottomBar controller={controller} />
        </div>
      </div>
    </main>
  );
}
