import React from "react";
import type { ITrackItem } from "@/features/editor/types";
import type { SequenceItemOptions } from "../base-sequence";
import { BaseSequence } from "../base-sequence";
import { AbsoluteFill } from "remotion";

interface AdjustmentLayerProps {
  item: ITrackItem;
  options: SequenceItemOptions;
}

export const AdjustmentLayer: React.FC<AdjustmentLayerProps> = ({ item, options }) => {
  const children = (
    <AbsoluteFill>
      <div
        className={`adjustment-item adjustment-${item.id}`}
        style={{
          width: "100%",
          height: "100%",
          border: "1px dashed rgba(255, 200, 0, 0.4)",
          boxSizing: "border-box",
        }}
      >
        <div
          style={{
            position: "absolute",
            top: 4,
            left: 4,
            fontSize: 10,
            color: "rgba(255, 200, 0, 0.6)",
            fontFamily: "monospace",
            pointerEvents: "none",
            userSelect: "none",
          }}
        >
          {item.name || "Adjustment"}
        </div>
      </div>
    </AbsoluteFill>
  );

  return BaseSequence({ item, options, children });
};
