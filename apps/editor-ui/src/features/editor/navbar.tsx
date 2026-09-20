import { useCallback, useEffect, useState, useRef } from "react";
import { Button } from "@/components/ui/button";
import { Icons } from "@/components/shared/icons";
import {
  Popover,
  PopoverContent,
  PopoverTrigger
} from "@/components/ui/popover";
import {
  ChevronDown,
  Download,
  Pencil,
  ProportionsIcon,
  ShareIcon
} from "lucide-react";
import { Label } from "@/components/ui/label";

import { useDownloadState } from "./store/use-download-state";
import { setExportRunner } from "@/features/editor/ai/export-bridge";
import { useNativeRuntime } from "./hooks/use-native-runtime";
import { nativeExportConfig } from "./native-export/config";
import { NativeExportSetupModal } from "./native-export-setup-modal";
import DownloadProgressModal from "./download-progress-modal";
import { ConnectorExportModal } from "./connector-export-modal";
import AutosizeInput from "@/components/ui/autosize-input";
import { debounce } from "lodash";
import {
  useIsLargeScreen,
  useIsMediumScreen,
  useIsSmallScreen
} from "@/hooks/use-media-query";

import { LogoIcons } from "@/components/shared/logos";
import Link from "next/link";
import MenuBar from "./menu-bar";
import { usePanelVisibility } from "./panel-visibility-context";
import { handleFileUpload } from "@/store/upload-store";
import { engineStore } from "./engine/engine-core";
import { setCanvas, setRotoscopePanelOpen, setShowVideoScopes, setWorkspace } from "./engine/commands";
import { useEngineSelector } from "./engine/engine-provider";
import { useCanUndo, useCanRedo } from "./engine/engine-hooks";
import { syncStoreTruthToNativeClock } from "./player/native-transport-driver";
import { showEditorNotice } from "./editor-notice";
import { nativePersistenceClient } from "./bridge/native-persistence-client";
import { nativeHistoryClient } from "./bridge/native-history-client";
import { hydrateFromNativeProject } from "./bridge/native-authority-hydrate";
import { isNativeShell } from "./bridge/native-event-bridge";
import { cn } from "@/lib/utils";
// Engine is single source of truth for project state


export default function Navbar({
  user,
  setProjectName,
  projectName
}: {
  user: any | null;
  setProjectName: (name: string) => void;
  projectName: string;
}) {
  const [title, setTitle] = useState(projectName);
  const isLargeScreen = useIsLargeScreen();
  const isMediumScreen = useIsMediumScreen();
  const isSmallScreen = useIsSmallScreen();
  const [connectorOpen, setConnectorOpen] = useState(false);
  const [connectorDest, setConnectorDest] = useState<"premiere" | "resolve">("premiere");
  const importFileRef = useRef<HTMLInputElement>(null);

  const { actions: downloadActions } = useDownloadState();
  const exportActionsRef = useRef(downloadActions);
  exportActionsRef.current = downloadActions;

  // Phase 3 cutover: in the shell Rust owns history (120 entries). Native
  // undo → hydrate Rust truth locally (LOAD_PROJECT skipHistory +
  // resetHistory + keyframe mirror + clock/audio/history refresh). A `false`
  // is an empty stack (decline — never also pop the TS stack, that would
  // double-undo); null is off-shell (web keeps engineStore). Failures are
  // explicit notices (Lock 7), never silent.
  const handleUndo = useCallback(async () => {
    if (!isNativeShell()) {
      // engineStore.dispatch(undo()) is a no-op: the reducer returns the same
      // state for UNDO/REDO, and dispatch() then early-returns. The actual
      // history logic lives in engineStore.undo()/redo() which is what we want.
      engineStore.undo();
      // Phase 3: undo rewrites playhead/history outside the transport commands —
      // push store truth into the native clock so it cannot diverge.
      syncStoreTruthToNativeClock();
      return;
    }
    try {
      const undone = await nativeHistoryClient.undo();
      if (undone === null) {
        engineStore.undo();
        syncStoreTruthToNativeClock();
        return;
      }
      if (!undone) return; // empty native stack: buttons already reflect it.
      const project = await nativePersistenceClient.getProject();
      if (!project) {
        showEditorNotice("Undo applied natively but the project could not be re-read.");
        return;
      }
      await hydrateFromNativeProject(project);
    } catch (error) {
      console.error("[navbar] native undo failed", error);
      showEditorNotice(`Undo failed: ${error instanceof Error ? error.message : error}`);
    }
  }, []);

  const handleRedo = useCallback(async () => {
    if (!isNativeShell()) {
      engineStore.redo();
      syncStoreTruthToNativeClock();
      return;
    }
    try {
      const redone = await nativeHistoryClient.redo();
      if (redone === null) {
        engineStore.redo();
        syncStoreTruthToNativeClock();
        return;
      }
      if (!redone) return; // empty native stack: buttons already reflect it.
      const project = await nativePersistenceClient.getProject();
      if (!project) {
        showEditorNotice("Redo applied natively but the project could not be re-read.");
        return;
      }
      await hydrateFromNativeProject(project);
    } catch (error) {
      console.error("[navbar] native redo failed", error);
      showEditorNotice(`Redo failed: ${error instanceof Error ? error.message : error}`);
    }
  }, []);

  // ── Native persistence (plan V2 Phase 8) ──────────────────────────────
  // Save persists the NATIVE store (the migration authority) via the
  // persistence client. Unmirrored TS-only edits are tracked migration debt,
  // never silently merged. Off-shell the client resolves null: fall back to
  // the web behavior (localStorage autosave keeps running untouched).
  const lastSavePathRef = useRef<string | null>(null);

  const handleSaveAs = useCallback(async () => {
    try {
      const path = await nativePersistenceClient.pickProjectPath("save");
      if (!path) return; // cancelled (or off-shell: null)
      const saved = await nativePersistenceClient.saveProject(path);
      if (!saved) {
        showEditorNotice("Save is unavailable outside the desktop app.");
        return;
      }
      lastSavePathRef.current = saved.path;
      showEditorNotice(`Project saved (${saved.bytes} bytes).`);
    } catch (error) {
      console.error("[navbar] project save failed", error);
      showEditorNotice(`Save failed: ${error instanceof Error ? error.message : error}`);
    }
  }, []);

  const handleSave = useCallback(async () => {
    try {
      const path = lastSavePathRef.current ?? (await nativePersistenceClient.pickProjectPath("save"));
      if (!path) return;
      const saved = await nativePersistenceClient.saveProject(path);
      if (!saved) {
        showEditorNotice("Save is unavailable outside the desktop app.");
        return;
      }
      lastSavePathRef.current = saved.path;
      showEditorNotice(`Project saved (${saved.bytes} bytes).`);
    } catch (error) {
      console.error("[navbar] project save failed", error);
      showEditorNotice(`Save failed: ${error instanceof Error ? error.message : error}`);
    }
  }, []);

  const handleOpen = useCallback(async () => {
    try {
      const path = await nativePersistenceClient.pickProjectPath("open");
      if (!path) return;
      const project = await nativePersistenceClient.loadProject(path);
      if (!project) {
        showEditorNotice("Open is unavailable outside the desktop app.");
        return;
      }
      // Hydration is TS-LOCAL by design: octavius_project_load already swapped
      // the native store (history dropped with the previous file), and the
      // Rust reducer rejects LoadProject — a facade round-trip would be a
      // pointless IPC returning false. Shared helper: skipHistory (Open is
      // not undoable) + resetHistory + keyframe mirror + clock/audio/history.
      await hydrateFromNativeProject(project);
      lastSavePathRef.current = path;
      showEditorNotice("Project opened.");
    } catch (error) {
      console.error("[navbar] project open failed", error);
      showEditorNotice(`Open failed: ${error instanceof Error ? error.message : error}`);
    }
  }, []);

  const canUndo = useCanUndo();
  const canRedo = useCanRedo();

  const workspace = useEngineSelector((s) => s.ui?.workspace ?? "edit");
  const { panelVisibility, togglePanel, togglePanelAnimated, setPanelVisible } = usePanelVisibility();

  const handleShowScopes = () => {
    setPanelVisible("videoScopes", true);
  };

  const handleShowColor = () => {
    engineStore.dispatch(setWorkspace("color"));
  };

  const handleShowEdit = () => {
    engineStore.dispatch(setWorkspace("edit"));
  };

  const handleImport = useCallback(() => {
    importFileRef.current?.click();
  }, []);

  const handleExport = useCallback(async () => {
    try {
      const { routeExport } = await import("./hooks/use-native-runtime");
      await routeExport((opts: { backend: "native" | "browser" }) => exportActionsRef.current.startExport(opts));
    } catch (error) {
      console.error("Export failed:", error instanceof Error ? error.message : "Unknown error");
      const { setExportState: setExportStateCmd } = await import("./engine/commands");
      engineStore.dispatch(setExportStateCmd({ exporting: false, exportStage: "error" }));
    }
  }, []);

  const handleConnectorExport = useCallback((dest: "premiere" | "resolve") => {
    setConnectorDest(dest);
    setConnectorOpen(true);
  }, []);

  // AI agent route to the same connector export dialog (export_connector_package tool).
  useEffect(() => {
    const onAgentConnector = (e: Event) => {
      const dest = (e as CustomEvent).detail?.destination;
      if (dest === "premiere" || dest === "resolve") handleConnectorExport(dest);
    };
    window.addEventListener("opentconnectorexport", onAgentConnector);
    return () => window.removeEventListener("opentconnectorexport", onAgentConnector);
  }, [handleConnectorExport]);

  useEffect(() => {
    setExportRunner(async (opts) => {
      try {
        const { routeExport } = await import("./hooks/use-native-runtime");
        await routeExport((o) => exportActionsRef.current.startExport(o));
        return { ok: true };
      } catch (e) {
        return { ok: false, error: String(e instanceof Error ? e.message : e) };
      }
    });
    return () => setExportRunner(null);
  }, []);

  const handleFileSelect = useCallback(
    async (e: React.ChangeEvent<HTMLInputElement>) => {
      const files = e.target.files ? Array.from(e.target.files) : [];
      if (files.length > 0) {
        await handleFileUpload(files);
      }
      if (importFileRef.current) importFileRef.current.value = "";
    },
    []
  );

  const handleCreateProject = async () => {};

  // Create a debounced function for setting the project name
  const debouncedSetProjectName = useCallback(
    debounce((name: string) => {
      console.log("Debounced setProjectName:", name);
      setProjectName(name);
    }, 2000), // 2 seconds delay
    []
  );

  // Update the debounced function whenever the title changes
  useEffect(() => {
    debouncedSetProjectName(title);
  }, [title, debouncedSetProjectName]);

  const handleTitleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    setTitle(e.target.value);
  };

  return (
    <div
      style={{
        display: "grid",
        gridTemplateColumns: isLargeScreen ? "320px 1fr 320px" : "1fr 1fr 1fr"
      }}
      className="studio-panel pointer-events-none relative z-[200] flex h-12 items-center border-b border-[rgba(255,255,255,0.05)] px-3"
    >
      <DownloadProgressModal />

      {/* Hidden file input for Import */}
      <input
        type="file"
        ref={importFileRef}
        multiple
        accept="video/*,image/*,audio/*"
        onChange={handleFileSelect}
        className="hidden"
      />

      <div className="flex items-center gap-2">
        <div className="pointer-events-auto flex h-10 w-8 items-center justify-center rounded-md invert dark:invert-0">
          <LogoIcons.editor />
        </div>
        <div className="pointer-events-auto min-w-0 text-[14px] font-medium text-foreground">
          Octavius Studio
        </div>

        <div className=" pointer-events-auto hidden h-10 items-center px-1.5 opacity-70 2xl:flex">
          <Button
            onClick={handleUndo}
            disabled={!canUndo}
            className={cn("text-muted-foreground", !canUndo && "opacity-40 cursor-not-allowed")}
            variant="ghost"
            size="icon"
          >
            <Icons.undo width={20} />
          </Button>
          <Button
            onClick={handleRedo}
            disabled={!canRedo}
            className={cn("text-muted-foreground", !canRedo && "opacity-40 cursor-not-allowed")}
            variant="ghost"
            size="icon"
          >
            <Icons.redo width={20} />
          </Button>
        </div>
      </div>

      <div className="flex h-12 items-center gap-0 pointer-events-auto">
        <MenuBar
          onImport={handleImport}
          onUndo={handleUndo}
          onRedo={handleRedo}
          onSave={handleSave}
          onSaveAs={handleSaveAs}
          onOpen={handleOpen}
          onShowScopes={handleShowScopes}
          onShowColor={handleShowColor}
          onShowEdit={handleShowEdit}
          fileInputRef={importFileRef}
          panelVisibility={panelVisibility}
          togglePanel={togglePanelAnimated}
          activeWorkspace={workspace}
          onCreateTrack={() => {
            window.dispatchEvent(new CustomEvent("opentrackmodal"));
          }}
          onOpenRotoscope={() => {
            togglePanelAnimated("rotoscopePanel");
          }}
          onExport={handleExport}
          onConnectorExport={handleConnectorExport}
        />
        <div className="ml-2 flex items-center rounded-lg bg-card border border-border/60 p-0.5 gap-0.5">
          <button
            aria-label="Edit workspace"
            className={cn(
              "flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md bg-primary/10 text-primary shadow-[0_0_8px_rgba(197,174,255,0.08)]"
            )}
          >
            <Pencil className="w-3.5 h-3.5 text-primary" />
            Edit
          </button>
        </div>
      </div>

      <style>{`@keyframes agentx-bounce{0%{transform:scale(1)}18%{transform:scale(0.96)}34%{transform:scale(1.035)}55%{transform:scale(0.99)}76%{transform:scale(1.012)}100%{transform:scale(1)}} .agentx-btn{transition:transform 220ms cubic-bezier(0.34,1.56,0.64,1), background-color 180ms ease, color 180ms ease} .agentx-btn:hover{transform:scale(1.03)} .agentx-btn:active{animation:agentx-bounce 380ms cubic-bezier(0.34,1.56,0.64,1)} @media(prefers-reduced-motion:reduce){.agentx-btn:hover{transform:none}.agentx-btn:active{animation:none}}`}</style>
      <div className="flex h-12 items-center justify-end gap-2">
        <div className=" pointer-events-auto flex h-10 items-center gap-2 rounded-md px-2.5">
          <Button
            variant="ghost"
            className="agentx-btn h-8 px-3.5 text-xs font-medium tracking-[0.12em] uppercase text-muted-foreground hover:text-foreground hover:bg-white/8 border border-border/60 rounded-full"
            onClick={() => togglePanel("aiChat")}
            title="Toggle Agent X"
          >
            Agent X
          </Button>

          <DownloadPopover />
        </div>
      </div>
      <ConnectorExportModal
        open={connectorOpen}
        onOpenChange={setConnectorOpen}
        destination={connectorDest}
      />
    </div>
  );
}

const DownloadPopover = () => {
  const isMediumScreen = useIsMediumScreen();
  const { actions, exportType, exporting } = useDownloadState();
  const { state: runtimeState, check: checkRuntime } = useNativeRuntime();
  const [isExportTypeOpen, setIsExportTypeOpen] = useState(false);
  const [open, setOpen] = useState(false);
  const [showSetupModal, setShowSetupModal] = useState(false);
  const exportLockRef = useRef(false);

  const handleExport = async () => {
    if (exportLockRef.current || exporting) return;
    exportLockRef.current = true;

    try {
      const { routeExport } = await import("./hooks/use-native-runtime");
      await routeExport(
        (opts: { backend: "native" | "browser" }) => actions.startExport(opts),
        () => setShowSetupModal(true),
      );
    } finally {
      exportLockRef.current = false;
    }
  };

  const handleBrowserExport = () => {
    setShowSetupModal(false);
    actions.startExport({ backend: "browser" });
  };

  const handleNativeReady = () => {
    setShowSetupModal(false);
    actions.startExport({ backend: "native" });
  };

  return (
    <>
      <DownloadProgressModal />
      <NativeExportSetupModal
        open={showSetupModal}
        onOpenChange={setShowSetupModal}
        state={runtimeState}
        onDetect={checkRuntime}
        onBrowserExport={handleBrowserExport}
        onReady={handleNativeReady}
      />
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger asChild>
          <Button
            disabled={exporting}
            className="flex h-9 gap-1.5 rounded-full border border-[rgba(180,150,255,0.4)] bg-gradient-to-b from-[#CDB9FF] via-[#B9A3FF] to-[#A48BF0] px-6 font-semibold text-[#1A1330] shadow-[0_1px_2px_rgba(0,0,0,0.2),0_4px_20px_rgba(180,150,255,0.25),inset_0_1px_0_rgba(255,255,255,0.25)] hover:from-[#D8C7FF] hover:via-[#C5AEFF] hover:to-[#B196F5] hover:shadow-[0_2px_4px_rgba(0,0,0,0.25),0_6px_28px_rgba(180,150,255,0.4),inset_0_1px_0_rgba(255,255,255,0.3)] transition-[background,box-shadow,border-color] duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
            size={isMediumScreen ? "sm" : "default"}
          >
            <span className="hidden md:block text-[13px] tracking-wide">Download</span>
          </Button>
        </PopoverTrigger>
        <PopoverContent
          align="end"
          className="bg-sidebar z-[250] flex w-60 flex-col gap-4"
        >
          <Label>Export settings</Label>

          <Popover open={isExportTypeOpen} onOpenChange={setIsExportTypeOpen}>
            <PopoverTrigger asChild>
              <Button className="w-full justify-between" variant="outline">
                <div>{exportType.toUpperCase()}</div>
                <ChevronDown width={16} />
              </Button>
            </PopoverTrigger>
            <PopoverContent className="bg-background z-[251] w-[--radix-popover-trigger-width] px-2 py-2">
              <div
                className="flex h-7 items-center rounded-sm px-3 text-sm hover:cursor-pointer hover:bg-zinc-800"
                onClick={() => {
                  actions.setExportType("mp4");
                  setIsExportTypeOpen(false);
                }}
              >
                MP4
              </div>
              <div
                className="flex h-7 items-center rounded-sm px-3 text-sm hover:cursor-pointer hover:bg-zinc-800"
                onClick={() => {
                  actions.setExportType("json");
                  setIsExportTypeOpen(false);
                }}
              >
                JSON
              </div>
            </PopoverContent>
          </Popover>

          <div>
            <Button onClick={handleExport} disabled={exporting} className="w-full">
              Export
            </Button>
          </div>
        </PopoverContent>
      </Popover>
    </>
  );
};

interface ResizeOptionProps {
  label: string;
  icon: string;
  value: ResizeValue;
  description: string;
}

interface ResizeValue {
  width: number;
  height: number;
  name: string;
}

const RESIZE_OPTIONS: ResizeOptionProps[] = [
  {
    label: "16:9",
    icon: "landscape",
    description: "YouTube ads",
    value: {
      width: 1920,
      height: 1080,
      name: "16:9"
    }
  },
  {
    label: "9:16",
    icon: "portrait",
    description: "TikTok, YouTube Shorts",
    value: {
      width: 1080,
      height: 1920,
      name: "9:16"
    }
  },
  {
    label: "1:1",
    icon: "square",
    description: "Instagram, Facebook posts",
    value: {
      width: 1080,
      height: 1080,
      name: "1:1"
    }
  }
];

const ResizeVideo = () => {
  const handleResize = (options: ResizeValue) => {
    engineStore.dispatch(setCanvas(options.width, options.height));
  };
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button className="z-10 h-7 gap-2" variant="outline" size={"sm"}>
          <ProportionsIcon className="h-4 w-4" />
          <div>Resize</div>
        </Button>
      </PopoverTrigger>
      <PopoverContent className="z-[250] w-60 px-2.5 py-3">
        <div className="text-sm">
          {RESIZE_OPTIONS.map((option, index) => (
            <ResizeOption
              key={index}
              label={option.label}
              icon={option.icon}
              value={option.value}
              handleResize={handleResize}
              description={option.description}
            />
          ))}
        </div>
      </PopoverContent>
    </Popover>
  );
};

const ResizeOption = ({
  label,
  icon,
  value,
  description,
  handleResize
}: ResizeOptionProps & { handleResize: (payload: ResizeValue) => void }) => {
  const Icon = Icons[icon as "text"];
  return (
    <div
      onClick={() => handleResize(value)}
      className="flex cursor-pointer items-center rounded-md p-2 hover:bg-zinc-50/10"
    >
      <div className="w-8 text-muted-foreground">
        <Icon size={20} />
      </div>
      <div>
        <div>{label}</div>
        <div className="text-xs text-muted-foreground">{description}</div>
      </div>
    </div>
  );
};


