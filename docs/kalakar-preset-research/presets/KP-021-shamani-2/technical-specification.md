# KP-021: Shamani 2 (`builtin-shamani-2`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM + HTML5 2D Canvas (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Condensed heavy uppercase white BaroPlain with gray shadow and white glow, paired with glowing bright-yellow (#F8F636) emphasized words and 3D canvas extrusion.

## Typography
- **Font Family**: `BaroPlain` (`Bold`, weight `700`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `2` / `1.0`
- **Text Transform / Align**: `uppercase` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: CSS inline-grid layering + drop-shadow + text-shadow glow + per-word <canvas aria-hidden='true'> (439x75) 3D extrusion

## Animations
- **Entrance**: `{'type': "Template's own: Brighten and settle", 'scope': 'all_captions'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `Template's own: Slow zoom · Tracking drift` / `None`
