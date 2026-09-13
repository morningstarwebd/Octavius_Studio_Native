import React from "react";
import type { ITrackItem } from "@/features/editor/types";
import type { SequenceItemOptions } from "../base-sequence";
import { BaseSequence } from "../base-sequence";
import { AbsoluteFill } from "remotion";

interface ColorMatteProps {
  item: ITrackItem;
  options: SequenceItemOptions;
}

export const ColorMatte: React.FC<ColorMatteProps> = ({ item, options }) => {
  const details = item.details || {};
  const color = (details as any).color || "#000000";
  const children = (
    <AbsoluteFill>
      <div
        className={`colormatte-item colormatte-${item.id}`}
        style={{
          width: "100%",
          height: "100%",
          backgroundColor: color,
        }}
      />
    </AbsoluteFill>
  );

  return BaseSequence({ item, options, children });
};
