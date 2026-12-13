# KP-005: Delhi (`builtin-delhi`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Clean InstrumentSans paired with 1.5x InstrumentSerifItalic glowing emphasized words fading in softly.

## Typography
- **Font Family**: `InstrumentSans` (`Regular`, weight `400`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: Multi-layer white text-shadow glow on emphasized InstrumentSerifItalic span

## Animations
- **Entrance**: `{'type': "Template's own: Fade in", 'scope': 'all_captions', 'observed_dom': 'opacity: 0.733333 on emphasized word; scale(0.71684) on page'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
