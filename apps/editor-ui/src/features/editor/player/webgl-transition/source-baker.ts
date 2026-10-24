import { getClipContainerStyles } from "../get-clip-source";

export function hashImageData(imgData: ImageData): number {
  const d = imgData.data;
  let h = 5381;
  for (let i = 0; i < d.length; i += 16) {
    h = ((h << 5) + h + d[i]) | 0;
  }
  return h;
}

export class SourceBaker {
  private bakeCanvasA: HTMLCanvasElement | null = null;
  private bakeCtxA: CanvasRenderingContext2D | null = null;
  private bakeCanvasB: HTMLCanvasElement | null = null;
  private bakeCtxB: CanvasRenderingContext2D | null = null;

  public bakeSourceFrame(
    source: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement,
    clipId: string,
    outputWidth: number,
    outputHeight: number,
    isOutgoing: boolean,
  ): HTMLCanvasElement | HTMLVideoElement | HTMLImageElement {
    const { cssFilter, cssTransform, cssTransformOrigin } = getClipContainerStyles(clipId);

    if (!cssFilter && !cssTransform) return source;

    if (isOutgoing) {
      if (!this.bakeCanvasA) {
        this.bakeCanvasA = document.createElement("canvas");
        this.bakeCtxA = this.bakeCanvasA.getContext("2d");
      }
    } else {
      if (!this.bakeCanvasB) {
        this.bakeCanvasB = document.createElement("canvas");
        this.bakeCtxB = this.bakeCanvasB.getContext("2d");
      }
    }

    const canvas = isOutgoing ? this.bakeCanvasA : this.bakeCanvasB;
    const ctx = isOutgoing ? this.bakeCtxA : this.bakeCtxB;
    if (!canvas || !ctx) return source;

    canvas.width = outputWidth;
    canvas.height = outputHeight;
    ctx.clearRect(0, 0, outputWidth, outputHeight);

    ctx.save();

    if (cssFilter) {
      ctx.filter = cssFilter;
    }

    if (cssTransform && cssTransform !== "none") {
      let originX = outputWidth / 2;
      let originY = outputHeight / 2;
      if (cssTransformOrigin) {
        const parts = cssTransformOrigin.split(/\s+/);
        if (parts.length >= 2) {
          const parseOrigin = (val: string, size: number): number => {
            if (val.endsWith("%")) return (size * parseFloat(val)) / 100;
            if (val.endsWith("px")) return parseFloat(val);
            if (val === "center") return size / 2;
            if (val === "left" || val === "top") return 0;
            if (val === "right" || val === "bottom") return size;
            return parseFloat(val) || size / 2;
          };
          originX = parseOrigin(parts[0], outputWidth);
          originY = parseOrigin(parts[1], outputHeight);
        }
      }

      ctx.translate(originX, originY);

      const matrixMatch = cssTransform.match(/matrix\(([^)]+)\)/);
      if (matrixMatch) {
        const values = matrixMatch[1].split(",").map((v) => parseFloat(v.trim()));
        if (values.length === 6) {
          ctx.transform(values[0], values[1], values[2], values[3], values[4], values[5]);
        }
      } else {
        const m3dMatch = cssTransform.match(/matrix3d\(([^)]+)\)/);
        if (m3dMatch) {
          const v = m3dMatch[1].split(",").map((x) => parseFloat(x.trim()));
          ctx.transform(v[0], v[1], v[4], v[5], v[12], v[13]);
        }
      }

      ctx.translate(-originX, -originY);
    }

    ctx.drawImage(source, 0, 0, outputWidth, outputHeight);
    ctx.restore();

    return canvas;
  }

  public reset(): void {
    this.bakeCanvasA = null;
    this.bakeCtxA = null;
    this.bakeCanvasB = null;
    this.bakeCtxB = null;
  }
}
