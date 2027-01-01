//! The Fast preview's GPU uploads (`GLGizmoTextureDisplacement.cpp:397-470, 6608-6645`):
//! the decoded layer box-filtered to at most `max_px` on its longer side, RGBA with alpha 255.

use super::{DecodedHeightTexture, TextureDisplacementLayer, decode_height_texture};

fn add_pixel(decoded: &DecodedHeightTexture, color: bool, si: usize, sum: &mut [u32; 3]) {
    if color {
        for (c, value) in sum.iter_mut().enumerate() {
            *value += u32::from(decoded.rgb[si * 3 + c]);
        }
    } else {
        let value = u32::from(decoded.pixels[si]);
        for slot in sum {
            *slot += value;
        }
    }
}

fn average_block(
    decoded: &DecodedHeightTexture,
    color: bool,
    (x0, x1, y0, y1): (i32, i32, i32, i32),
) -> [u8; 3] {
    let mut sum = [0u32; 3];
    let mut n = 0u32;
    for sy in y0..y1.min(decoded.height) {
        for sx in x0..x1.min(decoded.width) {
            n += 1;
            add_pixel(decoded, color, (sy * decoded.width + sx) as usize, &mut sum);
        }
    }
    let channel = |value: u32| value.checked_div(n).unwrap_or(0) as u8;
    [channel(sum[0]), channel(sum[1]), channel(sum[2])]
}

fn upload(
    decoded: &DecodedHeightTexture,
    max_px: i32,
    color_only: bool,
) -> Option<(i32, i32, Vec<u8>)> {
    if decoded.empty() || (color_only && !decoded.has_color()) {
        return None;
    }
    let scale = ((decoded.width.max(decoded.height) + max_px - 1) / max_px).max(1);
    let w = (decoded.width / scale).max(1);
    let h = (decoded.height / scale).max(1);
    let color = decoded.has_color();
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let x0 = x * decoded.width / w;
            let x1 = (x0 + 1).max((x + 1) * decoded.width / w);
            let y0 = y * decoded.height / h;
            let y1 = (y0 + 1).max((y + 1) * decoded.height / h);
            let di = ((y * w + x) * 4) as usize;
            rgba[di..di + 3].copy_from_slice(&average_block(decoded, color, (x0, x1, y0, y1)));
            rgba[di + 3] = 255;
        }
    }
    Some((w, h, rgba))
}

/// The height upload `get_layer_height_texture` hands the Fast shader.
pub fn layer_height_texture_rgba(
    layer: &TextureDisplacementLayer,
    max_px: i32,
) -> Option<(i32, i32, Vec<u8>)> {
    if layer.empty() {
        return None;
    }
    upload(&decode_height_texture(layer), max_px, false)
}

/// The colour upload `get_layer_color_texture` hands the Fast shader, null for a grey image.
pub fn layer_color_texture_rgba(
    layer: &TextureDisplacementLayer,
    max_px: i32,
) -> Option<(i32, i32, Vec<u8>)> {
    if layer.empty() || !layer.color_enabled {
        return None;
    }
    upload(&decode_height_texture(layer), max_px, true)
}
