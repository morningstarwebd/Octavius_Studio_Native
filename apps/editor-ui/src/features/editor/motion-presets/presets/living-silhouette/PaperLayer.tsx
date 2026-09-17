import React from 'react';
import type { LivingSilhouetteProps } from './schema';

/**
 * Paper background + grain + charcoal noise + ink bleed + vignette.
 *
 * The paper is a single rect with a subtle paper-tone gradient, then a
 * feTurbulence overlay provides fractal grain. A radial vignette darkens
 * the edges (very subtle, per the spec). Charcoal amount controls the
 * turbulence opacity; ink bleed adds a soft mid-tone overlay.
 */
export const PaperLayer: React.FC<{
  width: number;
  height: number;
  props: LivingSilhouetteProps;
}> = ({ width, height, props }) => {
  const id = 'paper-grad';
  const grainId = 'paper-grain';
  const bleedId = 'paper-bleed';
  const vignetteId = 'paper-vignette';

  // Pre-compute url(...) strings to avoid template-literal escaping issues
  // when authoring this file from a PowerShell here-string.
  const gradUrl = 'url(#' + id + ')';
  const grainUrl = 'url(#' + grainId + ')';
  const bleedUrl = 'url(#' + bleedId + ')';
  const vignetteUrl = 'url(#' + vignetteId + ')';

  // Grain frequency scales with output size so grain density looks the
  // same in 1080p and 4K.
  const grainBaseFreq = (1080 / Math.min(width, height)) * 0.9;

  return (
    <>
      <defs>
        <linearGradient id={id} x1="0%" y1="0%" x2="0%" y2="100%">
          <stop offset="0%" stopColor={props.paperColor} stopOpacity="1" />
          <stop
            offset="100%"
            stopColor={shade(props.paperColor, -0.04 * props.paperBrightness)}
            stopOpacity="1"
          />
        </linearGradient>
        <filter id={grainId} x="0%" y="0%" width="100%" height="100%">
          <feTurbulence
            type="fractalNoise"
            baseFrequency={grainBaseFreq}
            numOctaves="2"
            seed="7"
            stitchTiles="stitch"
          />
          <feColorMatrix
            type="matrix"
            values={
              '0 0 0 0 0  ' +
              '0 0 0 0 0  ' +
              '0 0 0 0 0  ' +
              '0 0 0 ' + (0.18 * props.paperGrain) + ' 0'
            }
          />
          <feComposite in2="SourceGraphic" operator="in" />
        </filter>
        <filter id={bleedId} x="-20%" y="-20%" width="140%" height="140%">
          <feGaussianBlur stdDeviation={Math.max(1, width * 0.004 * props.inkBleed)} />
        </filter>
        <radialGradient id={vignetteId} cx="50%" cy="50%" r="65%">
          <stop offset="55%" stopColor="#000" stopOpacity="0" />
          <stop offset="100%" stopColor="#000" stopOpacity={0.35 * props.vignetteAmount} />
        </radialGradient>
      </defs>

      {/* Paper base */}
      <rect x="0" y="0" width={width} height={height} fill={gradUrl} />

      {/* Charcoal noise overlay - very faint at 0, stronger at 1 */}
      <rect
        x="0"
        y="0"
        width={width}
        height={height}
        fill={props.paperColor}
        filter={grainUrl}
        opacity={0.5 * props.charcoalAmount}
        style={{ mixBlendMode: 'multiply' }}
      />

      {/* Atmosphere: a soft midtone bleed that gives the paper depth */}
      <rect
        x="0"
        y="0"
        width={width}
        height={height}
        fill={shade(props.paperColor, -0.08)}
        filter={bleedUrl}
        opacity={0.25 * props.atmosphere}
        style={{ mixBlendMode: 'multiply' }}
      />

      {/* Subtle paper grain on top (visible without becoming distracting) */}
      <rect
        x="0"
        y="0"
        width={width}
        height={height}
        fill={props.paperColor}
        filter={grainUrl}
        opacity={0.18 * props.paperGrain}
        style={{ mixBlendMode: 'multiply' }}
      />

      {/* Vignette */}
      <rect x="0" y="0" width={width} height={height} fill={vignetteUrl} />
    </>
  );
};

/**
 * Lighten/darken a hex color by `amount` (in [-1, 1]).
 */
function shade(hex: string, amount: number): string {
  const c = hex.replace('#', '');
  const num = parseInt(c.length === 3 ? c.split('').map((x) => x + x).join('') : c, 16);
  let r = (num >> 16) & 0xff;
  let g = (num >> 8) & 0xff;
  let b = num & 0xff;
  const t = amount < 0 ? 0 : 255;
  const p = Math.abs(amount);
  r = Math.round((t - r) * p) + r;
  g = Math.round((t - g) * p) + g;
  b = Math.round((t - b) * p) + b;
  return '#' + ((1 << 24) | (r << 16) | (g << 8) | b).toString(16).slice(1);
}