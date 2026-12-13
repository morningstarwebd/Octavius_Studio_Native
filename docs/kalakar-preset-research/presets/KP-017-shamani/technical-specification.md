# KP-017: Shamani (`builtin-shamani`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM + HTML5 2D Canvas (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Heavy geometric uppercase yellow-to-pale-cream gradient TheBoldFont with per-character sine-wave undulation, white 3D canvas extrusion, and yellow glow.

## Typography
- **Font Family**: `TheBoldFont` (`Black`, weight `900`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `uppercase` / `center`

## Colors & Effects
- **Primary**: `#FFF368`
- **Mechanism**: Background glow layer + per-character gradient spans with translateY wave + per-character <canvas aria-hidden='true'> 3D extrusion

## Animations
- **Entrance**: `{'type': 'None'}`
- **Word Transition**: `{'type': 'None'}`
- **Hold / Exit**: `Template's own: Slow zoom · Letter wave` / `None`
