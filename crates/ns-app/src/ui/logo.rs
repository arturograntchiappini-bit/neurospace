//! The Neurospace logo: the window icon and the texture of the welcome screen.

use std::cell::OnceCell;

use eframe::egui::{ColorImage, Context, IconData, TextureHandle, TextureOptions};

/// The 256 px rendering of the pixel-art logo (`assets/logo/render.py`).
const LOGO_PNG: &[u8] = include_bytes!("../../../../assets/logo/neurospace-256.png");

fn decode() -> Result<IconData, String> {
    eframe::icon_data::from_png_bytes(LOGO_PNG).map_err(|error| error.to_string())
}

/// The window and taskbar icon; `None` (after a note on stderr) when the logo cannot be decoded.
pub fn window_icon() -> Option<IconData> {
    decode()
        .inspect_err(|error| crate::log::record(&format!("no window icon: {error}")))
        .ok()
}

/// The logo as a texture, decoded once on first use and kept for the life of the application.
#[derive(Default)]
pub struct Logo {
    texture: OnceCell<Option<TextureHandle>>,
}

impl Logo {
    /// The texture, or `None` when the logo cannot be decoded (the screen then shows no logo).
    pub fn texture(&self, ctx: &Context) -> Option<&TextureHandle> {
        self.texture
            .get_or_init(|| {
                let icon = window_icon()?;
                let size = [icon.width as usize, icon.height as usize];
                let image = ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
                Some(ctx.load_texture("logo", image, TextureOptions::NEAREST))
            })
            .as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_decode_embedded_logo_as_256_square_rgba_with_transparent_corners() {
        let icon = decode().unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        assert_eq!(icon.rgba[3], 0, "the top-left pixel is outside the tile");
        let centre = (128 * 256 + 128) * 4;
        let rgb = &icon.rgba[centre..centre + 4];
        assert!(
            rgb == [0x1A, 0x6A, 0xE0, 255] || rgb == [255; 4],
            "the centre is tile or mark"
        );
    }

    #[test]
    fn should_load_logo_texture_once_when_asked_twice() {
        let ctx = Context::default();
        let logo = Logo::default();
        let first = logo.texture(&ctx).unwrap().id();
        assert_eq!(logo.texture(&ctx).unwrap().id(), first);
    }
}
