//! `TextureDisplacement.cpp:643-746`: texture detail classification and auto resolution.

use crate::texture_bake::IndexedTriangleSet;

use super::{
    DecodedHeightTexture, TextureDetail, TextureDisplacementLayer, Transform3d, V2Resolution,
    decode_height_texture,
};

pub fn analyze_texture_detail(layer: &TextureDisplacementLayer) -> TextureDetail {
    let mut out = TextureDetail::default();
    if layer.empty() {
        return out;
    }
    let mut raw = layer.clone();
    raw.smoothing = 0.0;
    let tex = decode_height_texture(&raw);
    let w = tex.width;
    let h = tex.height;
    if w >= 3 && h >= 3 {
        let mut sum = 0.0f64;
        let mut sharp = 0usize;
        let mut n = 0usize;
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let idx = y as usize * w as usize + x as usize;
                let dx = 0.5f32 * (f32::from(tex.pixels[idx + 1]) - f32::from(tex.pixels[idx - 1]));
                let dy = 0.5f32
                    * (f32::from(tex.pixels[idx + w as usize])
                        - f32::from(tex.pixels[idx - w as usize]));
                let mag = (dx * dx + dy * dy).sqrt();
                sum += f64::from(mag);
                sharp += usize::from(mag > 30.0);
                n += 1;
            }
        }
        out.mean_gradient = (sum / n as f64) as f32;
        out.sharp_fraction = sharp as f32 / n as f32;
        if out.sharp_fraction > 0.15 || out.mean_gradient > 50.0 {
            out.pixels_per_edge = 1.0;
        } else if out.sharp_fraction > 0.05 || out.mean_gradient > 20.0 {
            out.pixels_per_edge = 1.5;
        } else if out.mean_gradient > 8.0 {
            out.pixels_per_edge = 2.5;
        } else {
            out.pixels_per_edge = 4.0;
        }
        let mut bins = vec![0u32; 8 * 8 * 8];
        let npx = w as usize * h as usize;
        if tex.has_color() {
            for i in 0..npx {
                let index = (tex.rgb[i * 3] >> 5) as usize * 64
                    + (tex.rgb[i * 3 + 1] >> 5) as usize * 8
                    + (tex.rgb[i * 3 + 2] >> 5) as usize;
                bins[index] += 1;
            }
        } else {
            for i in 0..npx {
                bins[(tex.pixels[i] >> 2) as usize * 8] += 1;
            }
        }
        bins.sort_by(|a, b| b.cmp(a));
        let top: u64 = bins[..8].iter().map(|&v| u64::from(v)).sum();
        out.flat_share = (top as f64 / npx as f64) as f32;
        out.flat_colors = out.flat_share >= 0.85;
    }
    out
}

pub fn recommend_v2_resolution(
    mesh: &IndexedTriangleSet,
    layers: &[TextureDisplacementLayer],
    volume_to_world: &Transform3d,
) -> V2Resolution {
    let mut out = V2Resolution::default();
    if mesh.vertices.is_empty() {
        return out;
    }
    for layer in layers {
        if layer.empty() || layer.tiling_scale <= 0.0 {
            continue;
        }
        let tex: DecodedHeightTexture = decode_height_texture(layer);
        if tex.width <= 0 {
            continue;
        }
        let texel = layer.tiling_scale / tex.width as f32;
        if out.texel_mm <= 0.0 || texel < out.texel_mm {
            out.texel_mm = texel;
            out.pixels_per_edge = analyze_texture_detail(layer).pixels_per_edge;
        }
    }
    let mut bmin = [f64::MAX; 3];
    let mut bmax = [f64::MIN; 3];
    for vertex in &mesh.vertices {
        let w = volume_to_world.transform_point(crate::Point3d::new(
            f64::from(vertex[0]),
            f64::from(vertex[1]),
            f64::from(vertex[2]),
        ));
        let w = [w.x, w.y, w.z];
        for axis in 0..3 {
            bmin[axis] = bmin[axis].min(w[axis]);
            bmax[axis] = bmax[axis].max(w[axis]);
        }
    }
    let diag =
        ((bmax[0] - bmin[0]).powi(2) + (bmax[1] - bmin[1]).powi(2) + (bmax[2] - bmin[2]).powi(2))
            .sqrt();
    let mut edge = (diag / 250.0).clamp(0.05, 5.0);
    edge = 0.05f64.max((edge * 100.0).ceil() / 100.0);
    out.edge_mm = edge as f32;
    out.budget_k = 750;
    out.budget_bound = false;
    out
}
