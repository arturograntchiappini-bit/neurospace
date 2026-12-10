//! The QR code of a ticket, as an egui texture.

use std::hash::{DefaultHasher, Hash, Hasher};

use eframe::egui::{Color32, ColorImage, Context, Id, TextureHandle, TextureOptions};
use qrcode::{Color, QrCode};

/// Modules of white around the code that scanners need.
const QUIET_ZONE: usize = 4;
const TEXTURE_NAME: &str = "ns-qr";

/// Black modules on white, whatever the theme; `None` when `text` does not fit in a QR code.
fn qr_image(text: &str) -> Option<ColorImage> {
    let code = QrCode::new(text.as_bytes()).ok()?;
    let side = code.width() + 2 * QUIET_ZONE;
    let mut image = ColorImage::filled([side, side], Color32::WHITE);
    for (index, color) in code.to_colors().into_iter().enumerate() {
        if color == Color::Dark {
            let (row, column) = (index / code.width(), index % code.width());
            image.pixels[(row + QUIET_ZONE) * side + column + QUIET_ZONE] = Color32::BLACK;
        }
    }
    Some(image)
}

/// The texture of the QR code of `text`, made once per text and kept in the context (a texture
/// belongs to its context, so a process-wide cache would hand out dead handles).
pub fn qr_texture(ctx: &Context, text: &str) -> Option<TextureHandle> {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    let key = Id::NULL.with(hasher.finish());
    if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(key)) {
        return Some(texture);
    }
    let texture = ctx.load_texture(TEXTURE_NAME, qr_image(text)?, TextureOptions::NEAREST);
    ctx.data_mut(|data| data.insert_temp(key, texture.clone()));
    Some(texture)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_texture_should_encode_a_191_char_ticket() {
        let ticket = format!("ns1/{}", "A".repeat(187));
        assert_eq!(ticket.len(), 191);
        let ctx = Context::default();
        let texture = qr_texture(&ctx, &ticket).unwrap();
        let [width, height] = texture.size();
        assert_eq!(width, height);
        // At least version 6 (41 modules) plus a 4-module quiet zone on each side.
        assert!(width >= 41 + 2 * QUIET_ZONE, "{width}");
    }

    #[test]
    fn should_make_black_modules_on_a_white_quiet_zone() {
        let image = qr_image("ns1/x").unwrap();
        assert_eq!(image.pixels[0], Color32::WHITE);
        assert!(image.pixels.contains(&Color32::BLACK));
    }
}
