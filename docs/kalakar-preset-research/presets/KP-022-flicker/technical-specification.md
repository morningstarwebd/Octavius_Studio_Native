# KP-022: Flicker (`builtin-flicker`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Center-screen minimalist thin white HelveticaLight staggered above a giant wide futuristic ice-blue (#F0F6FC) Michroma word with soft glow.

## Typography
- **Font Family**: `HelveticaLight` (`normal`, weight `400`)
- **Base Font Size**: `32` (`px (UI base; 96px line 0, 192px Michroma line 1)`)
- **Letter Spacing / Line Height**: `0` / `0.9`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: Michroma word uses -webkit-text-stroke: 0.03em rgb(240,246,252) + 4-directional drop-shadow glow

## Animations
- **Entrance**: `{'type': "Template's own: Rise and fade", 'scope': 'all_captions', 'observed_dom': 'translateY(0.2588em) scale(0.281124) translateX(78.4px); opacity: 0.5556'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
