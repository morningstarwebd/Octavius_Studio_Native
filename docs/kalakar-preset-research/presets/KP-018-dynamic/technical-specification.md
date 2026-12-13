# KP-018: Dynamic (`builtin-dynamic`)

- **Tier**: Premium
- **Renderer**: HTML/CSS DOM (Remotion 1080x1920)
- **Screenshot**: [full-editor.png](./screenshots/full-editor.png)

## Summary
Multi-line editorial layout tilting InstrumentSerifItalic (-2deg) above a huge bold uppercase golden-yellow (#E4C813) Inter word sliding up with motion blur.

## Typography
- **Font Family**: `Inter` (`Medium`, weight `500`)
- **Base Font Size**: `11` (`px (UI base; 66px computed in DOM)`)
- **Letter Spacing / Line Height**: `0` / `0.9`
- **Text Transform / Align**: `none` / `center`

## Colors & Effects
- **Primary**: `#FFFFFF`
- **Mechanism**: Line 0 tilted -2deg in InstrumentSerifItalic; Line 1 uppercase Inter Bold #E4C813 with translateY + blur entrance

## Animations
- **Entrance**: `{'type': "Template's own: Slide in", 'scope': 'all_captions', 'observed_dom': 'translateY(22.89px) + opacity: 0.51 + filter: blur(12.30px)'}`
- **Word Transition**: `{'type': 'Same as other words'}`
- **Hold / Exit**: `None` / `None`
