# KP-024: Pop Up (`builtin-green-pop`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Punchy uppercase black-weight Montserrat captions with thick black text stroke and shadow; active word pops larger in neon green (#0BDD28) with horizontal width pulse.

## Typography
- **Font Family**: `Montserrat` (`Black`, weight `900`)
- **Base Font Size**: `24` (`px (UI base; 72px normal, 96.48px active word)`)
- **Letter Spacing / Line Height**: `0` / `1.1`
- **Text Transform / Align**: `uppercase` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: -webkit-text-stroke: 0.06em black; paint-order: stroke; filter: drop-shadow(...) + container scaleX pulse

## Animations
- **Entrance**: `{'type': "Template's own: Grow", 'scope': 'all_captions'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `Template's own: Width pulse` / `Template's own: Shrink back`
