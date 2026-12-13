# KP-011: Clean Motion (`builtin-clean-motion`)

- **Tier**: Free
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Minimal white Inter Semi Bold captions with a smooth upward rise-and-fade entrance per incoming word.

## Typography
- **Font Family**: `Inter` (`Semi Bold`, weight `600`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: Per-word opacity & translateY interpolation

## Animations
- **Entrance**: `{'type': "Template's own: Rise and fade", 'scope': 'all_captions', 'observed_dom': 'opacity: 0.622222; transform: translateY(15.1111px) -> opacity: 1; translateY(0px)'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
