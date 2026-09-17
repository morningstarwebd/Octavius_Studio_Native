"use client";

import React from "react";
import type { AppliedEffect } from "../data/video-effects";

/**
 * Context that carries accumulated adjustment-layer effects for each clip.
 * Key: clip ID, Value: array of adjustment effects to apply on top of the clip's own effects.
 * Built in composition.tsx, consumed in video.tsx.
 */
export const AdjustmentLayerContext = React.createContext<Map<string, AppliedEffect[]>>(new Map());
