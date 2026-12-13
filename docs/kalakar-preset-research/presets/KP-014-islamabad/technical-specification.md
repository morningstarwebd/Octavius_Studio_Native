# KP-014: Islamabad (`builtin-islamabad`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Bold condensed italic uppercase white Anton headline with per-letter horizontal blur-in reveal, paired with Caveat and Satisfy script tiers.

## Typography
- **Font Family**: `Poppins (UI) / Anton (DOM lines 0-2)` (`Medium (UI) / Italic 400 (DOM)`, weight `400`)
- **Base Font Size**: `13` (`px (UI base; 72px computed on Anton lines)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `uppercase` / `center`

## Colors & Effects
- **Primary**: `#F2FF00`
- **Mechanism**: Multi-tier typography (Anton uppercase italic + Caveat/Satisfy) with per-letter blur/translateX/scale entrance

## Animations
- **Entrance**: `{'type': "Template's own: Group slide · Letter slide · Circle draw-on · Letter pop-in · Blur in · Pop", 'scope': 'all_captions'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `Template's own: Slow grow` / `Template's own: Blur out`
