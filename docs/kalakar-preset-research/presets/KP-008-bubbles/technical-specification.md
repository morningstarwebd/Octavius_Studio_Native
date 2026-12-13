# KP-008: Bubbles (`builtin-bubble-style`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Single-line white Roboto Medium captions where the active word pops inside a rounded sage-green (#48A680) pill highlight.

## Typography
- **Font Family**: `Roboto` (`Medium`, weight `500`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `0.9`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: Active word injects <span aria-hidden='true'> backdrop with background-color: rgb(72,166,128), border-radius: 10px, transform: scale(1.06333)

## Animations
- **Entrance**: `{'type': "Template's own: Box pop", 'scope': 'all_captions'}`
- **Word Transition**: `{'type': 'Box pop', 'observed_dom': 'backdrop span scale(1.06333) on active word'}`
- **Hold / Exit**: `None` / `None`
