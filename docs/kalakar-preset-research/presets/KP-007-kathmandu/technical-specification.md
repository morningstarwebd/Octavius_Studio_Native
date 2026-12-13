# KP-007: Kathmandu (`builtin-kathmandu`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Large stacked lowercase bold neon-yellow (#F9FD45) Montserrat lines with tight negative tracking, olive-yellow glow, and crisp offset drop shadow.

## Typography
- **Font Family**: `Montserrat` (`Extra Bold`, weight `800`)
- **Base Font Size**: `50` (`px (UI base; DOM 201px on stacked lines)`)
- **Letter Spacing / Line Height**: `-8` / `1.1`
- **Text Transform / Align**: `lowercase` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: Vertical flex-direction: column lines with filter: drop-shadow(...) and multi-layer text-shadow glow

## Animations
- **Entrance**: `{'type': "Template's own: Rise and fade", 'scope': 'all_captions', 'observed_dom': 'opacity: 0.515671; transform: translateY(75.2816px)'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
