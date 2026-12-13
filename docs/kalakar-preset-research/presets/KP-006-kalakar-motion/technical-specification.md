# KP-006: Kalakar Motion (`builtin-kalakar-motion`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM + HTML5 2D Canvas (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Center-screen dynamic motion layout combining ivory InstrumentSerifItalic with huge crimson (#A6190D) uppercase Anton words sliding up with 2D canvas 3D extrusion depth.

## Typography
- **Font Family**: `InstrumentSerifItalic` (`Regular`, weight `400`)
- **Base Font Size**: `19` (`px (UI base)`)
- **Letter Spacing / Line Height**: `-3` / `0.9`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#FFFFF0`
- **Mechanism**: Each emphasized word mounts two <canvas aria-hidden='true'> elements (342x132 / 512x132) behind the Anton text to render 3D extrusion

## Animations
- **Entrance**: `{'type': "Template's own: Slide up", 'scope': 'all_captions', 'observed_dom': 'translateY(3.52911px) -> translateY(0px)'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
