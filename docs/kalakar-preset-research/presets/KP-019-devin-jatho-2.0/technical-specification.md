# KP-019: Devin Jatho 2.0 (`builtin-devin-jatho-2.0`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM + HTML5 2D Canvas (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Wide bold geometric uppercase stacked SairaExtraBoldWide: bright white glowing text above vivid crimson-red (#FA3C3A) emphasized words with pale-pink 3D depth.

## Typography
- **Font Family**: `SairaExtraBoldWide` (`Extra Bold`, weight `800`)
- **Base Font Size**: `17` (`px (UI base; 57px computed in DOM)`)
- **Letter Spacing / Line Height**: `0` / `0.9`
- **Text Transform / Align**: `uppercase` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: CSS inline-grid overlay (shadow/glow span + foreground span) + per-word <canvas aria-hidden='true'> 3D extrusion

## Animations
- **Entrance**: `{'type': "Template's own: Pop (emphasized) · Rise (spotlit)", 'scope': 'all_captions'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
