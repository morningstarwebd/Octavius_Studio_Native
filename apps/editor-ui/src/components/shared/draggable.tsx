import React, { cloneElement, type ReactElement } from "react";
import { setDragData } from "./drag-data";

// Persistent transparent element in DOM for suppressing native drag ghost.
// Exported so other drag sources (project-panel) can reuse it.
let _ghostEl: HTMLElement | null = null;
export function suppressDragGhost(e: React.DragEvent) {
  if (!_ghostEl) {
    const c = document.createElement("canvas");
    c.width = 1;
    c.height = 1;
    c.style.cssText = "position:fixed;top:0;left:0;width:1px;height:1px;opacity:0.01;pointer-events:none;z-index:-1;";
    document.body.appendChild(c);
    _ghostEl = c;
  }
  try {
    e.dataTransfer.setDragImage(_ghostEl, 0, 0);
  } catch {}
}

interface DraggableProps {
  children: ReactElement;
  data?: Record<string, any>;
  shouldDisplayPreview?: boolean;
  renderCustomPreview?: ReactElement;
}

const Draggable: React.FC<DraggableProps> = ({
  children,
  data = {},
}) => {
  const handleDragStart = (e: React.DragEvent<HTMLElement>) => {
    setDragData(data);
    e.dataTransfer.effectAllowed = "move";

    // Serialize drag data for timeline drop handler
    let jsonString = "{}";
    try {
      if (data && typeof data === 'object') {
        jsonString = JSON.stringify(data);
        JSON.parse(jsonString);
      }
    } catch (err) {
      console.error('Failed to serialize drag data:', err);
      jsonString = "{}";
    }
    e.dataTransfer.setData("text/plain", jsonString);

    // Suppress native drag ghost
    suppressDragGhost(e);

    document.body.style.cursor = "grabbing";
  };

  const handleDragEnd = () => {
    setDragData(null);
    document.body.style.cursor = "";
  };

  const childWithProps = cloneElement(children, {
    draggable: true,
    onDragStart: handleDragStart,
    onDragEnd: handleDragEnd,
    style: {
      ...(children.props as any)?.style
    }
  } as any);

  return childWithProps;
};

export default Draggable;
