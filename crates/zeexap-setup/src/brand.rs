use std::sync::Arc;

use eframe::egui::{ColorImage, IconData};

const LOGO_PNG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/zeexap-logo.png"
));
const LOGO_SIDE: u32 = 256;
const FALLBACK_COLOR: [u8; 4] = [0x0B, 0x1B, 0x3A, 0xFF];

pub struct Logo {
    pub image: ColorImage,
    pub icon: Arc<IconData>,
}

pub fn load() -> Logo {
    let rgba = decode();
    let width = rgba.width();
    let height = rgba.height();
    let pixels = rgba.into_raw();

    Logo {
        image: ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &pixels),
        icon: Arc::new(IconData {
            rgba: pixels,
            width,
            height,
        }),
    }
}

fn decode() -> image::RgbaImage {
    let decoded = image::load_from_memory_with_format(LOGO_PNG, image::ImageFormat::Png);
    let image = match decoded {
        Ok(image) => image,
        Err(_) => return fallback(),
    };

    image
        .resize_exact(LOGO_SIDE, LOGO_SIDE, image::imageops::FilterType::Lanczos3)
        .to_rgba8()
}

fn fallback() -> image::RgbaImage {
    image::RgbaImage::from_pixel(LOGO_SIDE, LOGO_SIDE, image::Rgba(FALLBACK_COLOR))
}
