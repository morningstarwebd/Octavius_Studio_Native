/**
 * FilmCraft `TimeInterpolation::ALL` (crates/project/src/lib.rs:570) — the
 * wire values, labels and order are the donor's. Kept in a plain module so the
 * contract can be tested without rendering React.
 *
 * FilmCraft's "Optical Flow" path is still frame blending (donor renderer
 * TODO). The native renderer reproduces that exact behaviour; no motion
 * estimation is claimed.
 */
export const TIME_INTERPOLATION_OPTIONS = [
  { value: "frameSampling", label: "Frame Sampling" },
  { value: "frameBlending", label: "Frame Blending" },
  { value: "opticalFlow", label: "Optical Flow" },
] as const;

export type TimeInterpolationWire = (typeof TIME_INTERPOLATION_OPTIONS)[number]["value"];

export const DEFAULT_TIME_INTERPOLATION: TimeInterpolationWire = "frameSampling";

export function isKnownTimeInterpolation(value: unknown): value is TimeInterpolationWire {
  return TIME_INTERPOLATION_OPTIONS.some((option) => option.value === value);
}
