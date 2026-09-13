export const calculateFrames = (
  display: { from: number; to: number },
  fps: number
) => {
  const safeFps = fps || 30;
  const safeFrom = display?.from ?? 0;
  const safeTo = display?.to ?? safeFrom + 1000;
  // Use Math.floor for start and Math.ceil for end to guarantee overlap
  // at clip boundaries. This prevents 1-frame black gaps from rounding.
  const from = Math.floor((safeFrom / 1000) * safeFps);
  const toFrame = Math.ceil((safeTo / 1000) * safeFps);
  const durationInFrames = Math.max(1, toFrame - from);
  return { from: Number.isFinite(from) ? from : 0, durationInFrames: Number.isFinite(durationInFrames) ? durationInFrames : 1 };
};
