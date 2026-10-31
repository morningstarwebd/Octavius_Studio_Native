"use client";

// ---------------------------------------------------------------------------
// EffectMaskEditor — canonical mask system applied to a single video effect.
//
// This is NOT a second masking architecture. It reuses the exact opacity-mask
// engine (MaskEditor UI, ClipMasks schema, drawing context, MaskOverlay,
// coverage evaluation) with the target switched from clip.details.masks to
//
//     effect.params.effectMasks : ClipMasks
//
// Semantic contract: mask = spatial selector for the effect.
//   output = input * (1 - maskA) + effect(input) * maskA
// Inversion belongs to each mask; feather/expansion come from the canonical
// evaluator. Multiple masks combine exactly like opacity masks.
// ---------------------------------------------------------------------------

import React, { useEffect } from "react";
import MaskEditor from "../../control-item/common/mask-editor";
import type { ClipMasks } from "../../engine/engine-core";
import { useMaskDrawing } from "../mask-drawing-context";
import type { AppliedEffect } from "../../data/video-effects";

interface EffectMaskEditorProps {
  effect: AppliedEffect;
  clipId: string;
  canvasWidth: number;
  canvasHeight: number;
  /** Host panel's UPDATE_EFFECT merge update (keeps existing dispatch behavior). */
  onUpdate: (key: string, value: unknown) => void;
  disabled?: boolean;
}

export const getEffectMasks = (effect: AppliedEffect | null | undefined): ClipMasks =>
  ((effect?.params as any)?.effectMasks as ClipMasks) ?? { masks: [], activeMaskId: null };

const EffectMaskEditor: React.FC<EffectMaskEditorProps> = ({
  effect,
  clipId,
  canvasWidth,
  canvasHeight,
  onUpdate,
  disabled,
}) => {
  const { enterDrawingMode, setActiveMaskTarget } = useMaskDrawing();
  const masks = getEffectMasks(effect);

  // While this editor is mounted (its effect row is expanded), its mask
  // handles are the ones shown over the preview.
  useEffect(() => {
    if (disabled) return;
    setActiveMaskTarget({ clipId, effectId: effect.id });
    return () => setActiveMaskTarget(null);
  }, [clipId, effect.id, disabled, setActiveMaskTarget]);

  return (
    <div className="mt-1 pt-1 border-t border-border/30">
      <MaskEditor
        masks={masks.masks.length > 0 ? masks : null}
        blendMode="normal"
        canvasWidth={canvasWidth}
        canvasHeight={canvasHeight}
        clipId={clipId}
        onMaskChange={(newMasks: ClipMasks) => onUpdate("effectMasks", newMasks)}
        onBlendModeChange={() => {}}
        onEnterDrawingMode={
          disabled ? undefined : () => enterDrawingMode({ clipId, effectId: effect.id })
        }
      />
    </div>
  );
};

export default EffectMaskEditor;
