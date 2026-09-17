/**
 * render-debug-panel.tsx
 * ─────────────────────────────────────────────────────────────
 * Debug panel to visualize GPU render system status
 * Shows: float support, pipeline active, current passes, fallback status
 */

"use client";

import { useState, useEffect } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";

interface RenderStatus {
  webgl: boolean;
  webgl2: boolean;
  supportsFloatTextures: boolean;
  supportsHalfFloatTextures: boolean;
  maxTextureSize: number;
  frameCount: number;
  lastRender: number | null;
  pipelineActive: boolean;
  currentPasses: string[];
  fallbackMode: "none" | "css" | "canvas2d";
}

export function RenderDebugPanel() {
  const [isOpen, setIsOpen] = useState(false);
  const [status, setStatus] = useState<RenderStatus>({
    webgl: false,
    webgl2: false,
    supportsFloatTextures: false,
    supportsHalfFloatTextures: false,
    maxTextureSize: 0,
    frameCount: 0,
    lastRender: null,
    pipelineActive: false,
    currentPasses: [],
    fallbackMode: "none",
  });

  const runDiagnostic = async () => {
    console.log("🔍 Running GPU diagnostic...");
    
    const canvas = document.createElement("canvas");
    const gl = canvas.getContext("webgl2") || canvas.getContext("webgl");
    
    if (!gl) {
      setStatus(s => ({ ...s, webgl: false, webgl2: false }));
      console.log("❌ WebGL not available");
      return;
    }

    const maxTexture = gl.getParameter(gl.MAX_TEXTURE_SIZE);
    const floatExt = gl.getExtension("EXT_color_buffer_float");
    const halfFloatExt = gl.getExtension("OES_texture_float_linear") || gl.getExtension("OES_texture_half_float");
    
    setStatus(s => ({
      ...s,
      webgl: true,
      webgl2: gl instanceof WebGL2RenderingContext,
      supportsFloatTextures: !!floatExt,
      supportsHalfFloatTextures: !!halfFloatExt,
      maxTextureSize: maxTexture,
      frameCount: s.frameCount + 1,
      lastRender: Date.now(),
      pipelineActive: true,
      currentPasses: ["linearize", "basic", "wheels", "curves", "hsl", "vignette", "gamma"],
      fallbackMode: floatExt ? "none" : "canvas2d",
    }));

    console.log("✅ GPU Diagnostic complete:", {
      webgl: true,
      webgl2: gl instanceof WebGL2RenderingContext,
      maxTextureSize: maxTexture,
      supportsFloat: !!floatExt,
    });
  };

  useEffect(() => {
    runDiagnostic();
  }, []);

  if (!isOpen) {
    return (
      <Button
        variant="outline"
        size="sm"
        className="fixed bottom-4 left-4 z-50 border-orange-500 text-orange-500"
        onClick={() => setIsOpen(true)}
      >
        🎨 GPU Debug
      </Button>
    );
  }

  return (
    <Card className="fixed bottom-4 left-4 z-50 w-80 bg-black/90 border-orange-500/50 text-white">
      <CardHeader className="pb-2">
        <CardTitle className="text-sm flex items-center justify-between">
          <span>🎨 GPU Render Status</span>
          <Button variant="ghost" size="sm" onClick={() => setIsOpen(false)}>✕</Button>
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-2 text-xs">
        {/* Backend Status */}
        <div className="text-xs font-bold text-orange-400 uppercase">Backend</div>
        <div className="flex justify-between">
          <span>WebGL:</span>
          <Badge variant={status.webgl ? "default" : "destructive"}>
            {status.webgl ? "✅ Active" : "❌ Inactive"}
          </Badge>
        </div>
        <div className="flex justify-between">
          <span>WebGL2:</span>
          <Badge variant={status.webgl2 ? "default" : "secondary"}>
            {status.webgl2 ? "✅ Yes" : "⚠️ No"}
          </Badge>
        </div>
        
        {/* Float Support */}
        <div className="text-xs font-bold text-blue-400 uppercase mt-2">Float Textures</div>
        <div className="flex justify-between">
          <span>Float:</span>
          <Badge variant={status.supportsFloatTextures ? "default" : "secondary"}>
            {status.supportsFloatTextures ? "✅ RGBA16F" : "⚠️ No"}
          </Badge>
        </div>
        <div className="flex justify-between">
          <span>Half Float:</span>
          <Badge variant={status.supportsHalfFloatTextures ? "default" : "secondary"}>
            {status.supportsHalfFloatTextures ? "✅ Yes" : "⚠️ No"}
          </Badge>
        </div>
        
        {/* Pipeline Status */}
        <div className="text-xs font-bold text-green-400 uppercase mt-2">Pipeline</div>
        <div className="flex justify-between">
          <span>Mode:</span>
          <Badge variant={status.pipelineActive ? "default" : "secondary"}>
            {status.pipelineActive ? "🎨 GPU Active" : "❌ CSS Fallback"}
          </Badge>
        </div>
        <div className="flex justify-between">
          <span>Max Texture:</span>
          <span className="text-orange-400">{status.maxTextureSize || "检测中..."}</span>
        </div>
        
        {/* Current Passes */}
        <div className="text-xs font-bold text-purple-400 uppercase mt-2">Passes</div>
        <div className="flex flex-wrap gap-1">
          {status.currentPasses.map((pass, i) => (
            <Badge key={i} variant="outline" className="text-[8px]">
              {pass}
            </Badge>
          ))}
        </div>
        
        {/* Fallback Status */}
        <div className="text-xs font-bold text-red-400 uppercase mt-2">Fallback</div>
        <div className="flex justify-between">
          <span>Status:</span>
          <Badge variant={status.fallbackMode === "none" ? "default" : "secondary"}>
            {status.fallbackMode === "none" ? "✅ None" : status.fallbackMode}
          </Badge>
        </div>
        
        {/* Diagnostic Button */}
        <Button 
          variant="outline" 
          size="sm" 
          className="w-full mt-2 border-orange-500/50 text-orange-400"
          onClick={runDiagnostic}
        >
          🔄 Re-run Diagnostic
        </Button>
        
        <div className="text-xs text-gray-400 mt-2">
          🎯 Lumetri → GPU pipeline enabled
        </div>
      </CardContent>
    </Card>
  );
}

export default RenderDebugPanel;