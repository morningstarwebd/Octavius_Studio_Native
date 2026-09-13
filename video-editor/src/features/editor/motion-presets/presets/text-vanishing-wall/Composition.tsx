import React from 'react';
import {
  AbsoluteFill,
  interpolate,
  useCurrentFrame,
  useVideoConfig,
} from 'remotion';
import type { TextVanishingWallProps } from './schema';
import { NEWSPAPER_LINES } from './data';

type Variant = 'square' | 'vertical' | 'landscape';

type LayoutSpec = {
  baseFontScale: number;
  fontCeilingPx: number;
  fontFloorPx: number;
  speed: number;
  carDepthPx: number;
  swayAmplitudePx: number;
  copies: number;
  chainY: number;
};

const LAYOUTS: Record<Variant, LayoutSpec> = {
  square: {
    baseFontScale: 0.075,
    fontCeilingPx: 86,
    fontFloorPx: 36,
    speed: 18,
    carDepthPx: 320,
    swayAmplitudePx: 10,
    copies: 6,
    chainY: 0.55,
  },
  vertical: {
    baseFontScale: 0.095,
    fontCeilingPx: 108,
    fontFloorPx: 38,
    speed: 22,
    carDepthPx: 380,
    swayAmplitudePx: 14,
    copies: 6,
    chainY: 0.58,
  },
  landscape: {
    baseFontScale: 0.06,
    fontCeilingPx: 72,
    fontFloorPx: 32,
    speed: 16,
    carDepthPx: 360,
    swayAmplitudePx: 16,
    copies: 7,
    chainY: 0.55,
  },
};

const clamp = (v: number, lo: number, hi: number) =>
  Math.max(lo, Math.min(hi, v));

/**
 * "Text Vanishing Wall" \xe2\x80\x94 a wide-angle GoPro camcorder in the
 * bottom-right corner films a single printing-press belt of text in
 * one-point perspective. The belt runs along the Z axis; its far end
 * vanishes into the upper-left of the frame.
 *
 * Each car carries a UNIQUE newspaper-style line so the strip reads
 * as a continuous flow of differentiated type. A faint sweep line
 * crosses the foreground to sell the press feel.
 */
const TextVanishingWallInner: React.FC<
  TextVanishingWallProps & { variant?: Variant }
> = (props) => {
  const variant: Variant = props.variant ?? 'landscape';
  const layout = LAYOUTS[variant];
  const frame = useCurrentFrame();
  const { width, height } = useVideoConfig();

  const baseSize = Math.min(width, height);
  const fontSize = clamp(
    Math.round(baseSize * layout.baseFontScale),
    layout.fontFloorPx,
    layout.fontCeilingPx
  );

  // Pick the line bank. A custom newline-separated string overrides
  // the default NEWSPAPER_LINES.
  const sourceLines =
    props.customLines && props.customLines.trim().length > 0
      ? props.customLines
          .split(/\r?\n/)
          .map((s) => s.trim())
          .filter(Boolean)
      : NEWSPAPER_LINES;

  // Build the belt with a per-copy offset so the same line is never
  // repeated twice in a row.
  const belt: string[] = [];
  for (let c = 0; c < layout.copies; c++) {
    const start = (c * 7) % sourceLines.length;
    for (let i = 0; i < sourceLines.length; i++) {
      belt.push(sourceLines[(start + i) % sourceLines.length]);
    }
  }
  const totalCars = belt.length;

  // Continuous belt. zOffset is how far the belt has scrolled toward
  // the camera (positive Z is toward the viewer in CSS 3D). Each
  // car's effectiveZ is (localZ - zOffset) wrapped so the camera
  // plane is at Z=0 and the far end is at -halfChain.
  const totalChainDepth = totalCars * layout.carDepthPx;
  const halfChain = totalChainDepth / 2;
  const visibleNear = halfChain * 0.55; // cars closer than this are culled
  const zOffset = (frame * layout.speed) % totalChainDepth;

  // The scene: tilted plane with one-point perspective to upper-left.
  const sceneStyle: React.CSSProperties = {
    position: 'absolute',
    inset: 0,
    perspective: '650px',
    perspectiveOrigin: '22% 28%',
    overflow: 'hidden',
    backgroundColor: props.colorBackground,
  };

  // rotateX tips the belt away (so cars get smaller in the distance);
  // rotateZ angles the belt diagonally so the far end sits upper-left.
  const wrapperStyle: React.CSSProperties = {
    position: 'absolute',
    left: 0,
    right: 0,
    top: `${(layout.chainY - 0.5) * 100}%`,
    height: 0,
    transformStyle: 'preserve-3d',
    transform: 'rotateX(64deg) rotateZ(-32deg)',
    transformOrigin: '50% 50%',
  };

  const beltStyle: React.CSSProperties = {
    position: 'absolute',
    left: '50%',
    top: 0,
    width: 0,
    height: 0,
    transformStyle: 'preserve-3d',
  };

  const renderCar = (absoluteIndex: number) => {
    const text = belt[absoluteIndex];
    const localZ = absoluteIndex * layout.carDepthPx;
    // Wrap into [0, totalChainDepth) and shift by -halfChain so the
    // camera plane is at Z=0.
    const wrapped =
      ((localZ - zOffset) % totalChainDepth + totalChainDepth) % totalChainDepth;
    const effectiveZ = wrapped - halfChain;
    const pastCamera = effectiveZ > visibleNear;

    // t: 0 = at the vanishing point (far), 1 = at the camera plane.
    const t = clamp(1 - (-effectiveZ) / halfChain, 0, 1);

    const sway =
      Math.sin((frame + absoluteIndex * 13) * 0.05) * layout.swayAmplitudePx;
    const micro = Math.sin((frame + absoluteIndex * 5) * 0.11) * 1.2;

    // Cars past the camera are invisible. Deep cars fade to the bg.
    const opacity = pastCamera
      ? 0
      : 0.45 + 0.55 * Math.pow(t, 0.65);

    // Ink-bleed shadow for the closest cars only.
    const textShadow =
      t > 0.6
        ? `0 0 ${Math.round((t - 0.6) * 8)}px ${props.colorText}55`
        : 'none';

    const carStyle: React.CSSProperties = {
      position: 'absolute',
      left: 0,
      top: 0,
      transform: `translate(-50%, -50%) translate3d(${sway}px, ${micro}px, ${effectiveZ}px)`,
      transformStyle: 'preserve-3d',
      whiteSpace: 'nowrap',
      color: props.colorText,
      fontFamily: props.fontFamily,
      fontSize,
      fontWeight: props.fontWeight,
      letterSpacing: 0,
      opacity,
      willChange: 'transform, opacity',
      textShadow,
    };

    return <div key={absoluteIndex} style={carStyle}>{text}</div>;
  };

  // The "impression roller" sweep: a thin tilted band that moves
  // across the foreground every few frames, selling the press feel.
  const sweepX = interpolate(
    frame % 90,
    [0, 90],
    [-width * 0.6, width * 1.6]
  );
  const sweepStyle: React.CSSProperties = {
    position: 'absolute',
    left: sweepX,
    top: -height * 0.3,
    width: 60,
    height: height * 1.6,
    background:
      'linear-gradient(90deg, transparent 0%, rgba(0,0,0,0.04) 45%, rgba(0,0,0,0.10) 50%, rgba(0,0,0,0.04) 55%, transparent 100%)',
    mixBlendMode: 'multiply',
    pointerEvents: 'none',
    transform: 'rotateZ(-32deg)',
    transformOrigin: 'top left',
  };

  return (
    <AbsoluteFill style={sceneStyle}>
      {/* Subtle vignette to anchor the eye on the vanishing point */}
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background:
            `radial-gradient(ellipse at 22% 28%, ${props.colorBackground}00 0%, ${props.colorBackground}AA 65%, ${props.colorBackground} 100%)`,
          pointerEvents: 'none',
        }}
      />
      <div style={wrapperStyle}>
        <div style={beltStyle}>
          {Array.from({ length: totalCars }).map((_, i) => renderCar(i))}
        </div>
      </div>
      {/* Press impression sweep */}
      <div style={sweepStyle} />
      {/* Bottom-right warm light (where the "camcorder" sits) */}
      <div
        style={{
          position: 'absolute',
          right: -width * 0.15,
          bottom: -height * 0.15,
          width: width * 0.7,
          height: width * 0.7,
          borderRadius: '50%',
          background: `radial-gradient(circle at 70% 70%, transparent 55%, ${props.colorAccent}1F 100%)`,
          pointerEvents: 'none',
          filter: 'blur(60px)',
        }}
      />
      {/* Top-left cool light to hint at a key light in the room */}
      <div
        style={{
          position: 'absolute',
          left: -width * 0.2,
          top: -height * 0.1,
          width: width * 0.6,
          height: width * 0.6,
          borderRadius: '50%',
          background: `radial-gradient(circle at 30% 30%, transparent 60%, ${props.colorAccent}10 100%)`,
          pointerEvents: 'none',
          filter: 'blur(50px)',
        }}
      />
    </AbsoluteFill>
  );
};

export const TextVanishingWallSquare: React.FC<TextVanishingWallProps> = (
  p
) => <TextVanishingWallInner {...p} variant="square" />;
export const TextVanishingWallVertical: React.FC<TextVanishingWallProps> = (
  p
) => <TextVanishingWallInner {...p} variant="vertical" />;
export const TextVanishingWallLandscape: React.FC<TextVanishingWallProps> = (
  p
) => <TextVanishingWallInner {...p} variant="landscape" />;
