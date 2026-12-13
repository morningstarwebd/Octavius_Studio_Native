# KP-035: Highlighted Word (`builtin-highlighted-word`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
White Semi Bold Montserrat text where the currently spoken word highlights dynamically in warm amber-orange (#F5A623).

## Typography
- **Font Family**: `Montserrat` (`Semi Bold`, weight `600`)
- **Base Font Size**: `24` (`px (UI base; 3x = 72px in 1080x1920)`)
- **Letter Spacing / Line Height**: `0` / `1.0`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: Per-word color swap on active word span

## Animations
- **Entrance**: `{'type': 'None'}`
- **Word Transition**: `{'type': 'Active word color switch (#FFFFFF -> #F5A623)'}`
- **Hold / Exit**: `None` / `None`
