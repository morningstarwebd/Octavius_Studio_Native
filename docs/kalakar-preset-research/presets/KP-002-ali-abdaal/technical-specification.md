# KP-002: Ali Abdaal (`builtin-ali-abdaal`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Clean white rounded pill card with spoken words in solid black Poppins Semi Bold, transitioning word fading in, and upcoming words at 25% opacity.

## Typography
- **Font Family**: `Poppins` (`Semi Bold`, weight `600`)
- **Base Font Size**: `36` (`px (UI base; 3x = 108px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#000000`
- **Mechanism**: Container pill #word-wrapper with padding 24px 36px, border-radius 26px, per-word color opacity progression

## Animations
- **Entrance**: `{'type': "Template's own: Fade up · Colour fade-up", 'scope': 'all_captions'}`
- **Word Transition**: `{'type': 'Colour fade-up', 'observed_dom': 'rgba(31,32,34,0.25) -> rgba(6,6,6,0.498) -> rgb(0,0,0)'}`
- **Hold / Exit**: `None` / `None`
