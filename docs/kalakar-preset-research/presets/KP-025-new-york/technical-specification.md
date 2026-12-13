# KP-025: New York (`builtin-new-york`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM + HTML5 2D Canvas (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Retro pixel-art off-white Pixellari captions (#F9FBF6) with crisp pixel drop shadow, jiggle canvas overlay, and bright cyan-blue (#02ABFA) box on emphasized words.

## Typography
- **Font Family**: `Pixellari` (`Regular`, weight `400`)
- **Base Font Size**: `36` (`px (UI base; 3x = 108px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#F9FBF6`
- **Mechanism**: #word-wrapper sets color: transparent while per-word <canvas aria-hidden='true' data-jiggle-overlay=''> renders the jiggling pixel glyph & cyan background

## Animations
- **Entrance**: `{'type': 'None'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `Template's own: Jiggle` / `None`
