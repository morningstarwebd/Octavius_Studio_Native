import React, { useEffect, useRef, useState } from "react";
import useLayoutStore from "./store/use-layout-store";
import { Button } from "@/components/ui/button";
import { useIsLargeScreen } from "@/hooks/use-media-query";
import { Icons } from "@/components/shared/icons";
import BasicText from "./control-item/basic-text";
import BasicCaption from "./control-item/basic-caption";
import BasicImage from "./control-item/basic-image";
import BasicVideo from "./control-item/basic-video";
import BasicAudio from "./control-item/basic-audio";
import { motion, PanInfo, useAnimation } from "framer-motion";
import ColorPicker from "@/components/color-picker";
import { Label } from "@/components/ui/label";
import { useEngineSelector, useEngineDispatch } from "./engine/engine-provider";
import { selectActiveClip } from "./engine/selectors";
import { updateDetails } from "./engine/commands";

const ActiveControlItem = ({
  trackItem,
  handleMenuItemClick
}: {
  trackItem?: any;
  handleMenuItemClick: (menuItem: string, label: string) => void;
}) => {
  return (
    <>
      {
        {
          text: <ItemText handleMenuItemClick={handleMenuItemClick} />,
          caption: <ItemCaption handleMenuItemClick={handleMenuItemClick} />,
          image: <ItemImage handleMenuItemClick={handleMenuItemClick} />,
          video: <ItemVideo handleMenuItemClick={handleMenuItemClick} />,
          audio: <ItemAudio handleMenuItemClick={handleMenuItemClick} />
        }[trackItem?.type as "text"]
      }
    </>
  );
};

const ColorPickerControl = ({
  trackItem
}: {
  trackItem?: any;
}) => {
  const [localValue, setLocalValue] = useState<string>("#ffffff");
  const [open, setOpen] = useState(false);
  const isLargeScreen = useIsLargeScreen();
  const engineDispatch = useEngineDispatch();

  useEffect(() => {
    // Get the current color from track item details based on type
    let currentColor = "#ffffff";
    if (trackItem?.type === "text") {
      currentColor = trackItem.details?.color || "#ffffff";
    } else if (trackItem?.type === "caption") {
      currentColor = trackItem.details?.appearedColor || "#ffffff";
    } else if (trackItem?.type === "image" || trackItem?.type === "video") {
      currentColor = trackItem.details?.background || "#ffffff";
    }
    setLocalValue(currentColor);
  }, [trackItem]);

  const handleColorChange = (color: string) => {
    setLocalValue(color);

    // Update the appropriate property based on track item type
    const updatePayload: any = {};

    if (trackItem?.type === "text") {
      updatePayload.color = color;
    } else if (trackItem?.type === "caption") {
      updatePayload.appearedColor = color;
    } else if (trackItem?.type === "image" || trackItem?.type === "video") {
      updatePayload.background = color;
    }

    engineDispatch(updateDetails(trackItem?.id || "", updatePayload));
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <Label className="font-sans text-xs font-semibold">Color</Label>
      <div className="flex items-center pb-4 justify-center">
        <ColorPicker
          value={localValue}
          format="hex"
          solid={true}
          onChange={handleColorChange}
        />
      </div>
    </div>
  );
};

const StrokeColorPickerControl = ({
  trackItem
}: {
  trackItem?: any;
}) => {
  const [localValue, setLocalValue] = useState<string>("#000000");
  const engineDispatch = useEngineDispatch();
  const [open, setOpen] = useState(false);
  const isLargeScreen = useIsLargeScreen();
  const { setControItemDrawerOpen } = useLayoutStore();

  useEffect(() => {
    // Get the current border color from track item details
    const currentBorderColor = trackItem?.details?.borderColor || "#000000";
    setLocalValue(currentBorderColor);
  }, [trackItem]);

  const handleColorChange = (color: string) => {
    setLocalValue(color);

    // Update the border color using the dispatch system
    engineDispatch(updateDetails(trackItem?.id || "", {
            borderColor: color
          }));
  };

  const handleClose = () => {
    setControItemDrawerOpen(false);
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <Label className="font-sans text-xs font-semibold">Stroke Color</Label>

      <div className="flex items-center pb-4 justify-center">
        <ColorPicker
          value={localValue}
          format="hex"
          solid={true}
          onChange={handleColorChange}
        />
      </div>
    </div>
  );
};

const ShadowColorPickerControl = ({
  trackItem
}: {
  trackItem?: any;
}) => {
  const [localValue, setLocalValue] = useState<string>("#000000");
  const engineDispatch = useEngineDispatch();
  const isLargeScreen = useIsLargeScreen();
  const { setControItemDrawerOpen } = useLayoutStore();

  useEffect(() => {
    // Get the current shadow color from track item details
    const currentShadowColor =
      trackItem?.details?.boxShadow?.color || "#000000";
    setLocalValue(currentShadowColor);
  }, [trackItem]);

  const handleColorChange = (color: string) => {
    setLocalValue(color);

    // Update the shadow color via engine command
    engineDispatch(updateDetails(trackItem?.id || "", {
      boxShadow: {
        ...trackItem?.details?.boxShadow,
        color: color
      }
    }));
  };

  const handleClose = () => {
    setControItemDrawerOpen(false);
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <Label className="font-sans text-xs font-semibold">Shadow Color</Label>

      <div className="flex items-center pb-4 justify-center">
        <ColorPicker
          value={localValue}
          format="hex"
          solid={true}
          onChange={handleColorChange}
        />
      </div>
    </div>
  );
};

const BackgroundColorPickerControl = ({
  trackItem
}: {
  trackItem?: any;
}) => {
  const [localValue, setLocalValue] = useState<string>("#ffffff");
  const engineDispatch = useEngineDispatch();
  const isLargeScreen = useIsLargeScreen();
  const { setControItemDrawerOpen } = useLayoutStore();

  useEffect(() => {
    // Get the current background color from track item details
    const currentBackgroundColor = trackItem?.details?.background || "#ffffff";
    setLocalValue(currentBackgroundColor);
  }, [trackItem]);

  const handleColorChange = (color: string) => {
    setLocalValue(color);

    // Update the background color using the dispatch system
    engineDispatch(updateDetails(trackItem?.id || "", {
            background: color
          }));
  };

  const handleClose = () => {
    setControItemDrawerOpen(false);
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <Label className="font-sans text-xs font-semibold">
        Background Color
      </Label>

      <div className="flex items-center pb-4 justify-center">
        <ColorPicker
          value={localValue}
          format="hex"
          solid={true}
          onChange={handleColorChange}
        />
      </div>
    </div>
  );
};

const CaptionAppearedColorPickerControl = ({
  trackItem
}: {
  trackItem?: any;
}) => {
  const [localValue, setLocalValue] = useState<string>("#ffffff");
  const engineDispatch = useEngineDispatch();
  const isLargeScreen = useIsLargeScreen();
  const { setControItemDrawerOpen } = useLayoutStore();

  useEffect(() => {
    // Get the current appeared color from track item details
    const currentAppearedColor = trackItem?.details?.appearedColor || "#ffffff";
    setLocalValue(currentAppearedColor);
  }, [trackItem]);

  const handleColorChange = (color: string) => {
    setLocalValue(color);

    // Update the appeared color using the dispatch system
    engineDispatch(updateDetails(trackItem?.id || "", {
            appearedColor: color
          }));
  };

  const handleClose = () => {
    setControItemDrawerOpen(false);
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <Label className="font-sans text-xs font-semibold">Appeared Color</Label>

      <div className="flex items-center pb-4 justify-center">
        <ColorPicker
          value={localValue}
          format="hex"
          solid={true}
          onChange={handleColorChange}
        />
      </div>
    </div>
  );
};

const CaptionActiveColorPickerControl = ({
  trackItem
}: {
  trackItem?: any;
}) => {
  const [localValue, setLocalValue] = useState<string>("#ffffff");
  const engineDispatch = useEngineDispatch();
  const isLargeScreen = useIsLargeScreen();
  const { setControItemDrawerOpen } = useLayoutStore();

  useEffect(() => {
    // Get the current active color from track item details
    const currentActiveColor = trackItem?.details?.activeColor || "#ffffff";
    setLocalValue(currentActiveColor);
  }, [trackItem]);

  const handleColorChange = (color: string) => {
    setLocalValue(color);

    // Update the active color using the dispatch system
    engineDispatch(updateDetails(trackItem?.id || "", {
            activeColor: color
          }));
  };

  const handleClose = () => {
    setControItemDrawerOpen(false);
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <Label className="font-sans text-xs font-semibold">Active Color</Label>

      <div className="flex items-center pb-4 justify-center">
        <ColorPicker
          value={localValue}
          format="hex"
          solid={true}
          onChange={handleColorChange}
        />
      </div>
    </div>
  );
};

const CaptionActiveFillColorPickerControl = ({
  trackItem
}: {
  trackItem?: any;
}) => {
  const [localValue, setLocalValue] = useState<string>("#ffffff");
  const engineDispatch = useEngineDispatch();
  const isLargeScreen = useIsLargeScreen();
  const { setControItemDrawerOpen } = useLayoutStore();

  useEffect(() => {
    // Get the current active fill color from track item details
    const currentActiveFillColor =
      trackItem?.details?.activeFillColor || "#ffffff";
    setLocalValue(currentActiveFillColor);
  }, [trackItem]);

  const handleColorChange = (color: string) => {
    setLocalValue(color);

    // Update the active fill color using the dispatch system
    engineDispatch(updateDetails(trackItem?.id || "", {
            activeFillColor: color
          }));
  };

  const handleClose = () => {
    setControItemDrawerOpen(false);
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <Label className="font-sans text-xs font-semibold">
        Active Fill Color
      </Label>

      <div className="flex items-center pb-4 justify-center">
        <ColorPicker
          value={localValue}
          format="hex"
          solid={true}
          onChange={handleColorChange}
        />
      </div>
    </div>
  );
};

const CaptionEmphasizeColorPickerControl = ({
  trackItem
}: {
  trackItem?: any;
}) => {
  const [localValue, setLocalValue] = useState<string>("#ffffff");
  const engineDispatch = useEngineDispatch();

  useEffect(() => {
    // Get the current active fill color from track item details
    const currentActiveFillColor =
      trackItem?.details?.isKeywordColor || "#ffffff";
    setLocalValue(currentActiveFillColor);
  }, [trackItem]);

  const handleColorChange = (color: string) => {
    setLocalValue(color);

    // Update the active fill color using the dispatch system
    engineDispatch(updateDetails(trackItem?.id || "", {
            isKeywordColor: color
          }));
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <Label className="font-sans text-xs font-semibold">Emphasize Color</Label>

      <div className="flex items-center pb-4 justify-center">
        <ColorPicker
          value={localValue}
          format="hex"
          solid={true}
          onChange={handleColorChange}
        />
      </div>
    </div>
  );
};

const ControlItem = ({
  trackItem,
  feature
}: {
  trackItem?: any;
  feature: string;
}) => {
  // First check if it's a custom feature (like strokeColor, color, shadowColor, backgroundColor, caption colors)
  if (feature === "strokeColor") {
    return <StrokeColorPickerControl trackItem={trackItem} />;
  }

  if (feature === "color") {
    return <ColorPickerControl trackItem={trackItem} />;
  }

  if (feature === "shadowColor") {
    return <ShadowColorPickerControl trackItem={trackItem} />;
  }

  if (feature === "backgroundColor") {
    return <BackgroundColorPickerControl trackItem={trackItem} />;
  }

  if (feature === "appearedColor") {
    return <CaptionAppearedColorPickerControl trackItem={trackItem} />;
  }

  if (feature === "activeColor") {
    return <CaptionActiveColorPickerControl trackItem={trackItem} />;
  }

  if (feature === "activeFillColor") {
    return <CaptionActiveFillColorPickerControl trackItem={trackItem} />;
  }
  if (feature === "emphasizeColor") {
    return <CaptionEmphasizeColorPickerControl trackItem={trackItem} />;
  }

  // Then check track item type for standard features
  return (
    <>
      {
{
          text: <BasicText type={feature} />,
          caption: <BasicCaption type={feature} />,
          image: <BasicImage type={feature} />,
          video: <BasicVideo type={feature} />,
          audio: <BasicAudio type={feature} />,
        }[trackItem?.type as "text"]
      }
    </>
  );
};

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

    // Close drawer if dragged down more than 50px or with sufficient velocity
    if (offset.y > 50 || velocity.y > 500) {
      setControItemDrawerOpen(false);
    } else {
      // Animate back to original position
      controls.start({
        y: 0,
        transition: { type: "spring", damping: 25, stiffness: 300 }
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
        damping: 25,
        stiffness: 300,
        duration: 0.3
      }
    },
    exit: {
      y: "100%",
      transition: {
        type: "spring",
        damping: 25,
        stiffness: 300,
        duration: 0.2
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
            transition={{ type: "spring", damping: 25, stiffness: 300 }}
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
type Item = {
  icon: React.ComponentType<{ width: number }>;
  label: string;
  id: string;
};

const ItemGroup = ({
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

const ItemText = ({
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

const ItemCaption = ({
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

const ItemImage = ({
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

const ItemVideo = ({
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

const ItemAudio = ({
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
