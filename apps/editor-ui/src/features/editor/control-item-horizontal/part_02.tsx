// Part 2 of the split module (mechanical; logic unchanged).
import { ActiveControlItem, ControlItem } from "./part_01";
import React, { useEffect, useRef, useState } from "react";
import useLayoutStore from "../store/use-layout-store";
import { Button } from "@/components/ui/button";
import { useIsLargeScreen } from "@/hooks/use-media-query";
import { Icons } from "@/components/shared/icons";
import { motion, PanInfo, useAnimation } from "framer-motion";
import { FRAMER_DRAWER, FRAMER_SPRING } from "@/lib/animation/drivers/framer";
import { useEngineSelector, useEngineDispatch } from "../engine/engine-provider";
import { selectActiveClip } from "../engine/selectors";


export default function ControlItemHorizontal() {
  // Engine is the single source of truth — no useStore for project data
  const activeClip = useEngineSelector(selectActiveClip);
  const engineDispatch = useEngineDispatch();
  const { setTrackItem: setLayoutTrackItem } = useLayoutStore();
  const isLargeScreen = useIsLargeScreen();
  const {
    setTypeControlItem,
    typeControlItem,
    setControItemDrawerOpen,
    controItemDrawerOpen,
    setLabelControlItem
  } = useLayoutStore();

  // Framer Motion controls
  const controls = useAnimation();

  // Keep layout store in sync with engine active clip (for panels that still read it)
  useEffect(() => {
    if (activeClip) {
      setLayoutTrackItem(activeClip as any);
    } else {
      setLayoutTrackItem(null);
    }
  }, [activeClip, setLayoutTrackItem]);

  // Use engine clip directly as trackItem
  const trackItem = activeClip as any;
  const handleMenuItemClick = (menuItem: string, label: string) => {
    if (!isLargeScreen) {
      setControItemDrawerOpen(true);
      setTypeControlItem(menuItem);
      setLabelControlItem(label);
    }
  };
  const drawerRef = useRef<HTMLDivElement>(null);
  const controlBarRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      const target = event.target as Node;

      const clickedOutsideDrawer =
        drawerRef.current && !drawerRef.current.contains(target);
      const clickedOutsideControlBar =
        controlBarRef.current && !controlBarRef.current.contains(target);

      if (clickedOutsideDrawer && clickedOutsideControlBar) {
        setControItemDrawerOpen(false);
      }
    }

    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  // Handle drag end with Framer Motion
  const handleDragEnd = (event: any, info: PanInfo) => {
    const { offset, velocity } = info;

    // Close drawer if dragged down past the shared threshold
    if (offset.y > FRAMER_DRAWER.dismissOffsetPx || velocity.y > FRAMER_DRAWER.dismissVelocity) {
      setControItemDrawerOpen(false);
    } else {
      // Animate back to original position
      controls.start({
        y: 0,
        transition: { type: "spring", ...FRAMER_SPRING }
      });
    }
  };

  // Animation variants
  const drawerVariants = {
    hidden: { y: "100%" },
    visible: {
      y: 0,
      transition: {
        type: "spring",
        ...FRAMER_SPRING,
        duration: FRAMER_DRAWER.visibleDuration
      }
    },
    exit: {
      y: "100%",
      transition: {
        type: "spring",
        ...FRAMER_SPRING,
        duration: FRAMER_DRAWER.exitDuration
      }
    }
  };

  return (
    <>
      <div className="flex h-12 items-center border-t overflow-hidden" ref={controlBarRef}>
        <div className="flex items-center overflow-x-auto px-4">
          {trackItem && (
            <ActiveControlItem
              trackItem={trackItem as any}
              handleMenuItemClick={handleMenuItemClick}
            />
          )}
        </div>
      </div>
      {!isLargeScreen && controItemDrawerOpen && (
        <motion.div
          className="fixed inset-0 z-[9999] flex items-end pointer-events-none"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
        >
          <motion.div
            ref={drawerRef}
            className="bg-background mb-12 w-full max-h-[80vh] min-h-[340px] rounded-t-lg border-t shadow-lg pointer-events-auto"
            initial={{ y: "100%" }}
            animate={{ y: 0 }}
            exit={{ y: "100%" }}
            transition={{ type: "spring", ...FRAMER_SPRING }}
          >
            <div className="flex flex-col h-full">
              <motion.div
                className="flex items-center justify-center p-4 cursor-grab active:cursor-grabbing touch-none"
                whileHover={{ scale: 1.05 }}
                whileTap={{ scale: 0.95 }}
              >
                <motion.div className="h-1 w-24 bg-zinc-700 rounded-full" />
              </motion.div>
              <div className="flex-1 overflow-auto">
                <ControlItem
                  trackItem={trackItem as any}
                  feature={typeControlItem}
                />
              </div>
            </div>
          </motion.div>
        </motion.div>
      )}
    </>
  );
}
export type Item = {
  icon: React.ComponentType<{ width: number }>;
  label: string;
  id: string;
};

export const ItemGroup = ({
  items,
  handleMenuItemClick
}: {
  items: Item[];
  handleMenuItemClick: (menuItem: string, label: string) => void;
}) => {
  const { typeControlItem } = useLayoutStore();
  return (
    <div className="flex items-center justify-center space-x-4 shrink-0 px-4">
      {items.map(({ label, id }, index) => {
        const isActive = typeControlItem === id;
        return (
          <Button
            key={index}
            onClick={() => handleMenuItemClick(id, label)}
            variant={isActive ? "default" : "ghost"}
            size={"sm"}
            className="text-muted-foreground"
          >
            {label}
          </Button>
        );
      })}
    </div>
  );
};

export const ItemText = ({
  handleMenuItemClick
}: {
  handleMenuItemClick: (menuItem: string, label: string) => void;
}) => (
  <ItemGroup
    items={[
      { icon: Icons.preset, label: "Preset", id: "textPreset" },
      { icon: Icons.style, label: "Styles", id: "textControls" },
      { icon: Icons.animation, label: "Animations", id: "animations" },
      { icon: Icons.fontStroke, label: "Stroke", id: "fontStroke" },
      { icon: Icons.fontShadow, label: "Shadow", id: "fontShadow" }
    ]}
    handleMenuItemClick={handleMenuItemClick}
  />
);

export const ItemCaption = ({
  handleMenuItemClick
}: {
  handleMenuItemClick: (menuItem: string, label: string) => void;
}) => (
  <ItemGroup
    items={[
      { icon: Icons.preset, label: "Preset", id: "captionPreset" },
      { icon: Icons.type, label: "Words", id: "captionWords" },
      { icon: Icons.style, label: "Styles", id: "textControls" },
      { icon: Icons.animation, label: "Colors", id: "captionColors" },
      { icon: Icons.fontStroke, label: "Stroke", id: "fontStroke" },
      { icon: Icons.fontShadow, label: "Shadow", id: "fontShadow" }
    ]}
    handleMenuItemClick={handleMenuItemClick}
  />
);

export const ItemImage = ({
  handleMenuItemClick
}: {
  handleMenuItemClick: (menuItem: string, label: string) => void;
}) => (
  <ItemGroup
    items={[
      { icon: Icons.crop, label: "Crop", id: "crop" },
      { icon: Icons.basic, label: "Basic", id: "basic" },
      { icon: Icons.animation, label: "Animations", id: "animations" },
      { icon: Icons.outline, label: "Outline", id: "outline" },
      { icon: Icons.shadow, label: "Shadow", id: "shadow" }
    ]}
    handleMenuItemClick={handleMenuItemClick}
  />
);

export const ItemVideo = ({
  handleMenuItemClick
}: {
  handleMenuItemClick: (menuItem: string, label: string) => void;
}) => (
  <ItemGroup
    items={[
      { icon: Icons.crop, label: "Crop", id: "crop" },
      { icon: Icons.basic, label: "Basic", id: "basic" },
      { icon: Icons.animation, label: "Animations", id: "animations" },
      { icon: Icons.outline, label: "Outline", id: "outline" },
      { icon: Icons.shadow, label: "Shadow", id: "shadow" }
    ]}
    handleMenuItemClick={handleMenuItemClick}
  />
);

export const ItemAudio = ({
  handleMenuItemClick
}: {
  handleMenuItemClick: (menuItem: string, label: string) => void;
}) => (
  <ItemGroup
    items={[
      { icon: Icons.audio, label: "Replace", id: "replace" },
      { icon: Icons.speed, label: "Speed", id: "speed" },
      { icon: Icons.volume, label: "Volume", id: "volume" }
    ]}
    handleMenuItemClick={handleMenuItemClick}
  />
);
