# KP-023: Underline (`builtin-underline`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Clean semi-bold white Inter captions with an animated jagged-edge hot-pink (#FF1493) highlighter sweep moving behind the spoken words.

## Typography
- **Font Family**: `Inter` (`Semi Bold`, weight `600`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: Animated <span aria-hidden='true'> with background-color: rgb(255,20,147), clip-path: polygon(...), transform: skewX(-3deg)

## Animations
- **Entrance**: `{'type': "Template's own: Marker sweep", 'scope': 'all_captions', 'observed_dom': 'width: 35.4848% animated sweep behind line'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
