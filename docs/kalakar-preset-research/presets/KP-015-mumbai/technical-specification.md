# KP-015: Mumbai (`builtin-mumbai`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM + HTML5 2D Canvas (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Bold uppercase gold/yellow-to-cream metallic gradient SmartSansStdBold with heavy 3D canvas depth extrusion and warm yellow glow.

## Typography
- **Font Family**: `SmartSansStdBold` (`Black`, weight `900`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `2` / `0.6`
- **Text Transform / Align**: `uppercase` / `center`

## Colors & Effects
- **Primary**: `#FFF7D6`
- **Mechanism**: CSS background-clip: text 5-stop metallic gradient + drop-shadow glow + per-word <canvas aria-hidden='true'> 3D extrusion

## Animations
- **Entrance**: `{'type': "Template's own: Blur in · Brighten and settle", 'scope': 'all_captions'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `Template's own: Slow zoom · Tracking drift` / `Template's own: Fade out`
