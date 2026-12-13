# KP-004: Lala (`builtin-lala`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Verified: Paritosh Anand. Handwritten white AuthorHandwriting script with soft drop shadow; active word rotates slightly and switches to Extra Bold while upcoming words stay transparent.

## Typography
- **Font Family**: `AuthorHandwriting` (`Regular`, weight `400`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: CSS filter: drop-shadow(rgba(0,0,0,0.55) 0px 3px 10px) + per-word opacity/rotation

## Animations
- **Entrance**: `{'type': 'None'}`
- **Word Transition**: `{'type': 'Word-by-word reveal (upcoming words rgba(0,0,0,0))'}`
- **Hold / Exit**: `None` / `None`
