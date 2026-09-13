# Rendering Specification

## Coordinate System
- Origin: top-left (0, 0)
- Units: pixels (f64)
- Rotation: clockwise degrees
- Anchor: 0.0–1.0 normalized (0,0 = top-left, 1,1 = bottom-right)
- Z-order: higher z-index draws on top

## Alpha Rules
- Compositing: source-over (`src + dst × (1 - src_a)`)
- Pre-multiplied: yes
- Blend: per-pixel alpha blending

## Color Rules
- Working space: linear sRGB (gamma-decoded)
- Load: convert sRGB → linear on texture upload
- Grade: apply color grading in linear
- Output: convert linear → sRGB for H.264 encoding
- Precision: f32 per channel internally, u8 for output

## Background Fill
- Input: background.type (solid), background.value (hex color)
- Math: dst = hex_to_rgba(value)
- Blend: replace (no compositing)

## Video/Image Positioning
- Input: transform.x, y, scaleX, scaleY, rotate, anchorX, anchorY
- Math:
  center = (width/2, height/2)
  anchor_px = (anchorX * src_width, anchorY * src_height)
  translate = (x + center_x - anchor_px_x, y + center_y - anchor_px_y)
  matrix = translate(translate) × rotate(rotate) × scale(scaleX, scaleY) × translate(-anchor_px)
- Blend: source-over alpha compositing

## Cropping
- Input: crop.top, right, bottom, left (pixels)
- Math: clipped_rect = (crop.left, crop.top, src_width - crop.left - crop.right, src_height - crop.top - crop.bottom)

## Opacity
- Input: compositing.opacity (0.0–1.0), transition_opacity (0.0–1.0)
- Math: effective_alpha = opacity × transition_opacity
- Blend: dst = src × effective_alpha + dst × (1 - src_a × effective_alpha)

## CSS Filter Effects
- blur: dst = gaussian_blur(src, radius)
- brightness: dst = src × (1 + brightness)
- contrast: dst = (src - 0.5) × (1 + contrast) + 0.5
- saturate: dst = lerp(greyscale(src), src, 1 + saturate)
- hue-rotate: dst = rotate_hue(src, degrees)
- sepia: dst = sepia_matrix × src
- grayscale: dst = grayscale_matrix × src
- invert: dst = 1 - src

## Transitions
- cross-fade: dst = outgoing × (1 - progress) + incoming × progress
- wipe: dst = progress > pixel_x / width ? incoming : outgoing
- slide: dst = translate(incoming, progress × width)

## Keyframe Interpolation
- Find surrounding keyframes: kf_before and kf_after
- Compute t = (time - kf_before.time) / (kf_after.time - kf_before.time)
- Apply easing: t_eased = easing_function(t)
- Interpolate: value = kf_before.value + (kf_after.value - kf_before.value) × t_eased

## Easing Functions
- linear: t
- ease: cubic_bezier(0.25, 0.1, 0.25, 1.0)
- ease-in: cubic_bezier(0.42, 0, 1.0, 1.0)
- ease-out: cubic_bezier(0, 0, 0.58, 1.0)
- ease-in-out: cubic_bezier(0.42, 0, 0.58, 1.0)
- step: floor(t × steps) / steps
