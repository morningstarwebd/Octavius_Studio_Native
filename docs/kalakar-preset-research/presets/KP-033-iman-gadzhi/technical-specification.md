# KP-033: Iman Gadzhi (`builtin-iman-gadzhi`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Clean white uppercase Mona Sans Semi Bold with soft Fade and blur in entrance and no effects or shadows.

## Typography
- **Font Family**: `Mona Sans` (`Semi Bold`, weight `600`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `uppercase` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: #word-wrapper text-transform: uppercase + opacity/blur interpolation

## Animations
- **Entrance**: `{'type': "Template's own: Fade and blur in", 'scope': 'all_captions', 'observed_dom': 'filter: blur(1.5px) settling to 0px'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
