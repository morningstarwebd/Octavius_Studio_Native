//! Colour parsing for the screen-recording overlay.
//!
//! Every colour the overlay paints arrives as `#RRGGBB`: `get_cursor_shape`
//! emits the artwork pair and the evaluation already normalises the user's click
//! effect colour (`normalize_click_effect_color` folds `#RGB` up and replaces
//! anything else with the documented default). One parser covers the shapes so
//! no other module in this crate guesses at a hex format, and so a value that
//! cannot be read returns `None` and lets the caller fall back to that default
//! instead of painting black. The wider CSS grammar (`rgb()`, `hsl()`,
//! gradients) belongs to the wallpaper field and lives in [`super::wallpaper`].

/// Parse an `#RRGGBB` / `#RGB` colour (case-insensitive) into 0..255 channels
/// with an opaque alpha. An optional leading `color:` token — the form the
/// wallpaper field stores — is ignored.
pub(crate) fn parse_hex_color(value: &str) -> Option<[u8; 4]> {
    let trimmed = value.trim();
    let hex = trimmed
        .strip_prefix("color:")
        .unwrap_or(trimmed)
        .trim()
        .strip_prefix('#')?;
    let nibble = |b: u8| (b as char).to_digit(16);
    let byte = |chars: &[u8]| -> Option<u8> {
        let hi = nibble(chars[0])?;
        let lo = nibble(chars[1])?;
        Some((hi * 16 + lo) as u8)
    };
    let short = |b: u8| -> Option<u8> { nibble(b).map(|d| (d * 0x11) as u8) };
    let bytes = hex.as_bytes();
    let rgb = match bytes.len() {
        3 => [short(bytes[0])?, short(bytes[1])?, short(bytes[2])?],
        6 => [
            byte(&bytes[0..2])?,
            byte(&bytes[2..4])?,
            byte(&bytes[4..6])?,
        ],
        _ => return None,
    };
    Some([rgb[0], rgb[1], rgb[2], 255])
}
