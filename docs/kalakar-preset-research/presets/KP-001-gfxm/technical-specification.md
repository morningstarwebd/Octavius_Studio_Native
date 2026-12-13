# KP-001: GFXM (`builtin-gfxm`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Verified: Imran Ali Dina (GFX Mentor). Huge condensed uppercase Anton emphasis with vertical yellow-to-burnt-orange gradient over smaller glowing white Libre Bodoni lowercase text.

## Typography
- **Font Family**: `Libre Bodoni` (`Regular`, weight `400`)
- **Base Font Size**: `35` (`px (UI base; 3x = 105px in 1080x1920 Remotion space)`)
- **Letter Spacing / Line Height**: `-8` / `1.0`
- **Text Transform / Align**: `lowercase` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: CSS background-clip: text gradient + multi-layer text-shadow + CSS filter blur on entrance

## Animations
- **Entrance**: `{'type': "Template's own: Soft focus", 'scope': 'all_captions', 'observed_dom': 'opacity: 0.367941; filter: blur(5.78px); scale(0.915801)'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
