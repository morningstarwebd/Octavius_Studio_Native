import React from "react";

export function useCurveRafSync(updateParam: (key: string, value: any) => void) {
  const rafRef = React.useRef<number | null>(null);
  const isDraggingRef = React.useRef(false);
  const pendingPointsRef = React.useRef<{ [key: string]: any }>({});
  const lastSyncRef = React.useRef(0);
  const updateParamRef = React.useRef(updateParam);
  updateParamRef.current = updateParam;

  const rafLoop = React.useCallback((time: number) => {
    if (!isDraggingRef.current) {
      rafRef.current = null;
      return;
    }
    if (time - lastSyncRef.current > 33) {
      const pending = pendingPointsRef.current;
      pendingPointsRef.current = {};
      if (Object.keys(pending).length > 0) {
        Object.entries(pending).forEach(([key, value]) => {
          updateParamRef.current(key, value);
        });
        lastSyncRef.current = time;
      }
    }
    rafRef.current = requestAnimationFrame(rafLoop);
  }, []);

  React.useEffect(() => {
    return () => {
      if (rafRef.current) {
        cancelAnimationFrame(rafRef.current);
      }
    };
  }, []);

  const queueDragPoint = React.useCallback((key: string, points: any) => {
    if (!isDraggingRef.current) {
      isDraggingRef.current = true;
      lastSyncRef.current = performance.now();
      if (!rafRef.current) {
        rafRef.current = requestAnimationFrame(rafLoop);
      }
    }
    pendingPointsRef.current[key] = points;
  }, [rafLoop]);

  const endDragPoint = React.useCallback((key: string, finalPoints?: any) => {
    isDraggingRef.current = false;
    if (rafRef.current) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    if (finalPoints) {
      updateParamRef.current(key, finalPoints);
    }
  }, []);

  const cancelRaf = React.useCallback(() => {
    if (rafRef.current) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    pendingPointsRef.current = {};
    isDraggingRef.current = false;
    lastSyncRef.current = 0;
  }, []);

  return { queueDragPoint, endDragPoint, cancelRaf };
}
