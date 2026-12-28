//! Regenerate the Windows resource and window icon from the shared vector artwork.
use std::fs;
fn main() {
    let source =
        resvg::usvg::Tree::from_data(include_bytes!("../brand.svg"), &Default::default()).unwrap();
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for size in sizes {
        let mut pix = tiny_skia::Pixmap::new(size, size).unwrap();
        let k = size as f32 / 256.;
        resvg::render(
            &source,
            tiny_skia::Transform::from_scale(k, k),
            &mut pix.as_mut(),
        );
        let png = pix.encode_png().unwrap();
        if size == 64 {
            fs::write("window.png", &png).unwrap();
        }
        let offset = 6 + sizes.len() * 16 + data.len();
        ico.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend((offset as u32).to_le_bytes());
        data.extend(png);
    }
    ico.extend(data);
    fs::write("icon.ico", ico).unwrap();
}
