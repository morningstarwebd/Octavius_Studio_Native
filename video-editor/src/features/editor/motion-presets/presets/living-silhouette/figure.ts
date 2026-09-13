/**
 * Authored figure for the Living Silhouette preset.
 *
 * Coordinates are in a unit canvas where (0,0) is top-left and (1,1) is
 * bottom-right. The figure is a hunched, fragile silhouette composed of
 * dozens of overlapping sketch strokes that reconstruct themselves
 * continuously to give the impression of a living hand-drawn drawing.
 *
 * Strokes are grouped by anatomical region so the entry animation
 * (Sketch Formation) can construct the figure in a believable order:
 *   ground -> legs -> torso -> arms -> head -> detail.
 */

export type Stroke = {
  /** A polyline in unit space. Each [x, y] point is independent. */
  points: Array<[number, number]>;
  /** Region tag controls entry order and a small extra-jitter bias. */
  region: 'ground' | 'legs' | 'torso' | 'arms' | 'head' | 'detail';
  /** Optional stroke weight bias (1 = normal). */
  weight?: number;
  /** Optional z-bias for which strokes are most unstable. */
  instability?: number;
};

/**
 * The reference image shows a hunched, forward-leaning figure with heavy
 * ragged strokes and a head bowed slightly to the figure's right.
 * We model the figure occupying roughly the central column, slightly
 * below the vertical midline, head around y=0.18, feet at y=0.95.
 */
export const figureStrokes: Stroke[] = [
  // ---- ground sketch lines under the feet ----
  { region: 'ground', points: [[0.30, 0.96], [0.34, 0.97], [0.38, 0.965], [0.42, 0.975]] },
  { region: 'ground', points: [[0.55, 0.965], [0.60, 0.97], [0.66, 0.96]] },
  { region: 'ground', points: [[0.32, 0.985], [0.50, 0.99], [0.70, 0.985]] },
  { region: 'ground', points: [[0.45, 0.995], [0.52, 0.998], [0.60, 0.992]], weight: 0.8 },

  // ---- legs (ragged, slightly bowed) ----
  { region: 'legs', points: [[0.41, 0.94], [0.42, 0.86], [0.43, 0.78], [0.44, 0.70]], weight: 1.1 },
  { region: 'legs', points: [[0.55, 0.94], [0.56, 0.85], [0.57, 0.76], [0.575, 0.68]], weight: 1.1 },
  { region: 'legs', points: [[0.45, 0.93], [0.50, 0.85], [0.54, 0.74], [0.56, 0.66]], weight: 0.9, instability: 0.6 },
  { region: 'legs', points: [[0.43, 0.78], [0.46, 0.74], [0.50, 0.70]], weight: 0.7 },
  { region: 'legs', points: [[0.50, 0.82], [0.52, 0.78], [0.55, 0.74]], weight: 0.7 },

  // ---- torso (heavy, hunched, dense) ----
  { region: 'torso', points: [[0.42, 0.70], [0.40, 0.62], [0.39, 0.55], [0.40, 0.48], [0.44, 0.42]], weight: 1.3 },
  { region: 'torso', points: [[0.58, 0.66], [0.60, 0.58], [0.60, 0.50], [0.58, 0.43], [0.55, 0.40]], weight: 1.3 },
  { region: 'torso', points: [[0.45, 0.65], [0.50, 0.60], [0.55, 0.58], [0.58, 0.55]], weight: 1.0 },
  { region: 'torso', points: [[0.43, 0.55], [0.50, 0.52], [0.55, 0.52], [0.58, 0.50]], weight: 0.9 },
  { region: 'torso', points: [[0.42, 0.48], [0.48, 0.45], [0.54, 0.44], [0.58, 0.45]], weight: 0.9 },
  // cross-hatch fill for torso density
  { region: 'torso', points: [[0.44, 0.62], [0.50, 0.60], [0.55, 0.62]], weight: 0.6, instability: 0.4 },
  { region: 'torso', points: [[0.46, 0.55], [0.52, 0.54]], weight: 0.6, instability: 0.4 },
  { region: 'torso', points: [[0.45, 0.50], [0.52, 0.49]], weight: 0.6, instability: 0.4 },

  // ---- arms (long, hanging, ragged) ----
  { region: 'arms', points: [[0.40, 0.55], [0.36, 0.62], [0.33, 0.70], [0.32, 0.78], [0.33, 0.84]], weight: 1.1 },
  { region: 'arms', points: [[0.60, 0.55], [0.64, 0.62], [0.66, 0.70], [0.66, 0.78], [0.64, 0.84]], weight: 1.1 },
  { region: 'arms', points: [[0.35, 0.72], [0.32, 0.80]], weight: 0.7, instability: 0.7 },
  { region: 'arms', points: [[0.62, 0.72], [0.65, 0.80]], weight: 0.7, instability: 0.7 },
  { region: 'arms', points: [[0.32, 0.85], [0.34, 0.88], [0.36, 0.86]], weight: 0.8 },
  { region: 'arms', points: [[0.64, 0.85], [0.66, 0.88], [0.65, 0.90]], weight: 0.8 },

  // ---- head (bowed forward, dense cluster) ----
  { region: 'head', points: [[0.44, 0.42], [0.48, 0.36], [0.54, 0.32], [0.60, 0.30], [0.66, 0.31], [0.70, 0.34]], weight: 1.4 },
  { region: 'head', points: [[0.46, 0.40], [0.50, 0.34], [0.56, 0.30], [0.62, 0.28]], weight: 1.2 },
  { region: 'head', points: [[0.60, 0.30], [0.66, 0.32], [0.70, 0.36], [0.70, 0.40]], weight: 1.1 },
  { region: 'head', points: [[0.52, 0.32], [0.56, 0.30], [0.60, 0.30]], weight: 0.9, instability: 0.5 },
  { region: 'head', points: [[0.58, 0.30], [0.62, 0.30]], weight: 0.7, instability: 0.5 },

  // ---- detail strokes (texture, hair, ragged edges) ----
  { region: 'detail', points: [[0.50, 0.28], [0.54, 0.26], [0.58, 0.27]], weight: 0.7, instability: 0.9 },
  { region: 'detail', points: [[0.55, 0.32], [0.58, 0.34]], weight: 0.6, instability: 0.9 },
  { region: 'detail', points: [[0.42, 0.62], [0.40, 0.66]], weight: 0.6, instability: 0.8 },
  { region: 'detail', points: [[0.60, 0.62], [0.62, 0.66]], weight: 0.6, instability: 0.8 },
  { region: 'detail', points: [[0.38, 0.55], [0.36, 0.58]], weight: 0.6, instability: 0.8 },
  { region: 'detail', points: [[0.62, 0.55], [0.64, 0.58]], weight: 0.6, instability: 0.8 },
];

/**
 * Construction order for the entry animation "Sketch Formation".
 * Each region gets a normalized progress that ramps 0 -> 1 over its slice.
 */
export const constructionOrder: ReadonlyArray<Stroke['region']> = [
  'ground',
  'legs',
  'torso',
  'arms',
  'head',
  'detail',
];