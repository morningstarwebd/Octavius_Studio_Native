import type React from "react";

export interface GpuVideoWrapperProps {
  children: React.ReactNode;
  width: number;
  height: number;
  effects?: Array<{
    /** Instance identity. Two same-kind effects on one clip differ ONLY by
     *  this id, so it is what keeps their passes independent — without it the
     *  GPU path can only key state by `kind` and collapses duplicates. */
    id?: string;
    kind: string;
    params: Record<string, unknown>;
    enabled?: boolean;
  }>;
  className?: string;
  cssFilter?: string;
  globalGrading?: {
    enabled: boolean;
    params: Record<string, unknown>;
  };
  maskStyle?: React.CSSProperties;
}

// ============================================
// VERTEX SHADER
// ============================================

export type ChainTarget = { framebuffer: WebGLFramebuffer; texture: WebGLTexture };
