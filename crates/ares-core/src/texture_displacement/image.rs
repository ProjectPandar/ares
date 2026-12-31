//! `TextureDisplacement.cpp:190-641`: height smoothing, image adjustments and downscale.

use super::{DecodedHeightTexture, TextureAdjustments};

const SOURCE_BLUR_SPAN: f32 = 0.05;
const SOURCE_BLUR_MAX_PX: f32 = 48.0;

fn wrap(index: i32, n: i32) -> i32 {
    (index % n + n) % n
}

fn smooth_height_pixels_box(pixels: &mut [u8], width: i32, height: i32, radius: i32) {
    if radius <= 0 || width <= 0 || height <= 0 || pixels.len() != width as usize * height as usize
    {
        return;
    }
    let window = 2 * radius + 1;
    let inv = 1.0f32 / window as f32;
    let w = width as usize;
    let h = height as usize;
    let mut tmp = vec![0u8; pixels.len()];
    for _pass in 0..2 {
        for y in 0..h {
            let src = &pixels[y * w..(y + 1) * w];
            let dst = &mut tmp[y * w..(y + 1) * w];
            let mut sum = 0u32;
            for k in -radius..=radius {
                sum += u32::from(src[wrap(k, width) as usize]);
            }
            for x in 0..w {
                dst[x] = (sum as f32 * inv).round() as u8;
                sum += u32::from(src[wrap(x as i32 + radius + 1, width) as usize]);
                sum -= u32::from(src[wrap(x as i32 - radius, width) as usize]);
            }
        }
        for x in 0..w {
            let mut sum = 0u32;
            for k in -radius..=radius {
                sum += u32::from(tmp[wrap(k, height) as usize * w + x]);
            }
            for y in 0..h {
                let add = tmp[wrap(y as i32 + radius + 1, height) as usize * w + x];
                let sub = tmp[wrap(y as i32 - radius, height) as usize * w + x];
                pixels[y * w + x] = (sum as f32 * inv).round() as u8;
                sum += u32::from(add);
                sum -= u32::from(sub);
            }
        }
    }
}

pub(super) fn smooth_height_pixels(pixels: &mut [u8], width: i32, height: i32, radius: f32) {
    if radius <= 0.0
        || width <= 0
        || height <= 0
        || pixels.len() != width as usize * height as usize
    {
        return;
    }
    let whole = (radius.ceil() as i32).max(1);
    let mix = (radius / whole as f32).clamp(0.0, 1.0);
    let raw = if mix < 0.999 {
        Some(pixels.to_vec())
    } else {
        None
    };
    smooth_height_pixels_box(pixels, width, height, whole);
    if let Some(raw) = raw {
        for (dst, src) in pixels.iter_mut().zip(raw) {
            let v = f32::from(src) + (f32::from(*dst) - f32::from(src)) * mix;
            *dst = v.round() as u8;
        }
    }
}

fn unsharp_radius(width: i32, height: i32) -> f32 {
    (0.002f32 * width.min(height) as f32).max(1.0)
}

fn apply_brightness(v: f32, b: f32) -> f32 {
    if b >= 0.0 {
        v + b * (1.0 - v)
    } else {
        v * (1.0 + b)
    }
}

fn apply_contrast(v: f32, c: f32) -> f32 {
    let gain = if c >= 0.0 {
        1.0 / (1.0 - c).max(1e-3)
    } else {
        1.0 + c
    };
    (v - 0.5) * gain + 0.5
}

pub(super) fn adjustment_blur_radius(blur: f32, width: i32, height: i32) -> f32 {
    if blur <= 0.0 || width <= 0 || height <= 0 {
        return 0.0;
    }
    let span = SOURCE_BLUR_SPAN * width.min(height) as f32;
    blur.clamp(0.0, 1.0) * span.min(SOURCE_BLUR_MAX_PX)
}

fn adjust_channel_spatial(channel: &mut [u8], width: i32, height: i32, blur: f32, sharpness: f32) {
    if blur > 0.0 {
        smooth_height_pixels(
            channel,
            width,
            height,
            adjustment_blur_radius(blur, width, height),
        );
    }
    if sharpness <= 0.0 {
        return;
    }
    let mut base = channel.to_vec();
    smooth_height_pixels(&mut base, width, height, unsharp_radius(width, height));
    let amount = 1.5 * sharpness.clamp(0.0, 1.0);
    for (dst, &src) in channel.iter_mut().zip(&base) {
        let v = f32::from(*dst) + amount * (f32::from(*dst) - f32::from(src));
        *dst = v.clamp(0.0, 255.0).round() as u8;
    }
}

pub(super) fn apply_texture_adjustments(
    src: &DecodedHeightTexture,
    adj: &TextureAdjustments,
) -> DecodedHeightTexture {
    let mut out = src.clone();
    if src.empty() || adj.identity() {
        return out;
    }
    let w = out.width;
    let h = out.height;
    let n = w as usize * h as usize;
    let brightness = adj.brightness.clamp(-1.0, 1.0);
    let contrast = adj.contrast.clamp(-1.0, 0.999);
    let blur = adj.blur.clamp(0.0, 1.0);
    let sharpness = adj.sharpness.clamp(0.0, 1.0);
    let mut tone = [0u8; 256];
    for (i, slot) in tone.iter_mut().enumerate() {
        let mut v = i as f32 / 255.0;
        v = apply_brightness(v, brightness);
        v = apply_contrast(v, contrast);
        *slot = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    if !out.has_color() {
        for px in &mut out.pixels {
            *px = tone[*px as usize];
        }
        adjust_channel_spatial(&mut out.pixels, w, h, blur, sharpness);
        return out;
    }
    let theta = adj.hue_deg * (std::f64::consts::PI as f32) / 180.0;
    let c = theta.cos();
    let s = theta.sin();
    let m = [
        0.213 + c * 0.787 - s * 0.213,
        0.715 - c * 0.715 - s * 0.715,
        0.072 - c * 0.072 + s * 0.928,
        0.213 - c * 0.213 + s * 0.143,
        0.715 + c * 0.285 + s * 0.140,
        0.072 - c * 0.072 - s * 0.283,
        0.213 - c * 0.213 - s * 0.787,
        0.715 - c * 0.715 + s * 0.715,
        0.072 + c * 0.928 + s * 0.072,
    ];
    let turn_hue = adj.hue_deg != 0.0;
    for i in 0..n {
        let rr = f32::from(tone[out.rgb[i * 3] as usize]);
        let gg = f32::from(tone[out.rgb[i * 3 + 1] as usize]);
        let bb = f32::from(tone[out.rgb[i * 3 + 2] as usize]);
        let nr = if turn_hue {
            m[0] * rr + m[1] * gg + m[2] * bb
        } else {
            rr
        };
        let ng = if turn_hue {
            m[3] * rr + m[4] * gg + m[5] * bb
        } else {
            gg
        };
        let nb = if turn_hue {
            m[6] * rr + m[7] * gg + m[8] * bb
        } else {
            bb
        };
        out.rgb[i * 3] = nr.clamp(0.0, 255.0).round() as u8;
        out.rgb[i * 3 + 1] = ng.clamp(0.0, 255.0).round() as u8;
        out.rgb[i * 3 + 2] = nb.clamp(0.0, 255.0).round() as u8;
    }
    if blur > 0.0 || sharpness > 0.0 {
        for ch in 0..3 {
            let mut channel: Vec<u8> = out.rgb.as_chunks::<3>().0.iter().map(|p| p[ch]).collect();
            adjust_channel_spatial(&mut channel, w, h, blur, sharpness);
            for (dst, &value) in out.rgb.as_chunks_mut::<3>().0.iter_mut().zip(&channel) {
                dst[ch] = value;
            }
        }
    }
    for i in 0..n {
        let l = 0.299 * f64::from(out.rgb[i * 3])
            + 0.587 * f64::from(out.rgb[i * 3 + 1])
            + 0.114 * f64::from(out.rgb[i * 3 + 2]);
        out.pixels[i] = l.round() as u8;
    }
    out
}

pub(super) fn smooth_color_channels(result: &mut DecodedHeightTexture, radius: f32) {
    for c in 0..3 {
        let mut channel: Vec<u8> = result.rgb.as_chunks::<3>().0.iter().map(|p| p[c]).collect();
        smooth_height_pixels(&mut channel, result.width, result.height, radius);
        for (dst, &value) in result.rgb.as_chunks_mut::<3>().0.iter_mut().zip(&channel) {
            dst[c] = value;
        }
    }
}
