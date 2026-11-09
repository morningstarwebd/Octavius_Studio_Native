// Part 1 of the split module (mechanical; logic unchanged).
import { ItemAudio, ItemCaption, ItemImage, ItemText, ItemVideo } from "./part_02";
import React, { useEffect, useRef, useState } from "react";
import useLayoutStore from "../store/use-layout-store";
import { useIsLargeScreen } from "@/hooks/use-media-query";
import BasicText from "../control-item/basic-text";
import BasicCaption from "../control-item/basic-caption";
import BasicImage from "../control-item/basic-image";
import BasicVideo from "../control-item/basic-video";
import BasicAudio from "../control-item/basic-audio";
import ColorPicker from "@/components/color-picker";
import { Label } from "@/components/ui/label";
import { useEngineSelector, useEngineDispatch } from "../engine/engine-provider";
import { updateDetails } from "../engine/commands";


export const ActiveControlItem = ({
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

export const ColorPickerControl = ({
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

export const StrokeColorPickerControl = ({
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

export const ShadowColorPickerControl = ({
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

export const BackgroundColorPickerControl = ({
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

export const CaptionAppearedColorPickerControl = ({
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

export const CaptionActiveColorPickerControl = ({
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

export const CaptionActiveFillColorPickerControl = ({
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

export const CaptionEmphasizeColorPickerControl = ({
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

export const ControlItem = ({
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
