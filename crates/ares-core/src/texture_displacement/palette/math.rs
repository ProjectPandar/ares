//! sRGB/Lab conversion, CIEDE2000 and the palette lookup quantizer
//! (`GLGizmoTextureDisplacement.cpp:320-400, 6063-6113`).

pub(crate) const PALETTE_LUT_EDGE: i32 = 24;
pub const PREFER_PURE_DE: f32 = 2.0;

pub(crate) fn srgb_to_lab(c: [f32; 3]) -> [f32; 3] {
    let lin = |v: f32| {
        if v > 0.04045 {
            ((v + 0.055) / 1.055).powf(2.4)
        } else {
            v / 12.92
        }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f32| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

pub(crate) fn delta_e00(l: [f32; 3], r: [f32; 3]) -> f32 {
    let ([l1, a1, b1], [l2, a2, b2]) = (l, r);
    let rad2deg = |rad: f32| 360.0 * rad / (2.0 * std::f32::consts::PI);
    let deg2rad = |deg: f32| (2.0 * std::f32::consts::PI * deg) / 360.0;
    let avg_l = (l1 + l2) / 2.0;
    let c1 = (a1.powf(2.0) + b1.powf(2.0)).sqrt();
    let c2 = (a2.powf(2.0) + b2.powf(2.0)).sqrt();
    let avg_c = (c1 + c2) / 2.0;
    let g = (1.0 - (avg_c.powf(7.0) / (avg_c.powf(7.0) + 25.0f32.powf(7.0))).sqrt()) / 2.0;
    let a1p = a1 * (1.0 + g);
    let a2p = a2 * (1.0 + g);
    let c1p = (a1p.powf(2.0) + b1.powf(2.0)).sqrt();
    let c2p = (a2p.powf(2.0) + b2.powf(2.0)).sqrt();
    let avg_cp = (c1p + c2p) / 2.0;
    let mut h1p = rad2deg(b1.atan2(a1p));
    if h1p < 0.0 {
        h1p += 360.0;
    }
    let mut h2p = rad2deg(b2.atan2(a2p));
    if h2p < 0.0 {
        h2p += 360.0;
    }
    let avg_hp = if (h1p - h2p).abs() > 180.0 {
        (h1p + h2p + 360.0) / 2.0
    } else {
        (h1p + h2p) / 2.0
    };
    let t = 1.0 - 0.17 * (deg2rad(avg_hp - 30.0)).cos()
        + 0.24 * (deg2rad(2.0 * avg_hp)).cos()
        + 0.32 * (deg2rad(3.0 * avg_hp + 6.0)).cos()
        - 0.2 * (deg2rad(4.0 * avg_hp - 63.0)).cos();
    let mut delta_hp = h2p - h1p;
    if delta_hp.abs() > 180.0 {
        if h2p <= h1p {
            delta_hp += 360.0;
        } else {
            delta_hp -= 360.0;
        }
    }
    let delta_lp = l2 - l1;
    let delta_cp = c2p - c1p;
    delta_hp = 2.0 * (c1p * c2p).sqrt() * (deg2rad(delta_hp) / 2.0).sin();
    let sl = 1.0 + ((0.015 * (avg_l - 50.0).powf(2.0)) / (20.0 + (avg_l - 50.0).powf(2.0)).sqrt());
    let sc = 1.0 + 0.045 * avg_cp;
    let sh = 1.0 + 0.015 * avg_cp * t;
    let delta_ro = 30.0 * (-(((avg_hp - 275.0) / 25.0).powf(2.0))).exp();
    let rc = 2.0 * (avg_cp.powf(7.0) / (avg_cp.powf(7.0) + 25.0f32.powf(7.0))).sqrt();
    let rt = -rc * (2.0 * deg2rad(delta_ro)).sin();
    let (kl, kc, kh) = (1.0f32, 1.0f32, 1.0f32);
    ((delta_lp / (kl * sl)).powf(2.0)
        + (delta_cp / (kc * sc)).powf(2.0)
        + (delta_hp / (kh * sh)).powf(2.0)
        + rt * (delta_cp / (kc * sc)) * (delta_hp / (kh * sh)))
        .sqrt()
}

pub(crate) fn color_to_hex(rgb: [f32; 3]) -> String {
    let channel = |v: f32| (v * 255.0) as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        channel(rgb[0]),
        channel(rgb[1]),
        channel(rgb[2])
    )
}

pub(crate) fn hex_to_color(hex: &str) -> Option<[f32; 3]> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&digits[i * 2..i * 2 + 2], 16).ok();
    Some([
        channel(0)? as f32 * (1.0f32 / 255.0),
        channel(1)? as f32 * (1.0f32 / 255.0),
        channel(2)? as f32 * (1.0f32 / 255.0),
    ])
}

pub struct PaletteQuantizer {
    lut: Vec<u8>,
}

fn quantize_lab(
    lab0: [f32; 3],
    palette: &[super::PrintableColor],
    palette_lab: &[[f32; 3]],
) -> usize {
    let mut best = 0usize;
    let mut best_pure = -1i32;
    let mut best_d = f32::MAX;
    let mut best_pure_d = f32::MAX;
    for (i, lab) in palette_lab.iter().enumerate() {
        let d = delta_e00(lab0, *lab);
        if d < best_d {
            best_d = d;
            best = i;
        }
        if !palette[i].is_mix() && d < best_pure_d {
            best_pure_d = d;
            best_pure = i as i32;
        }
    }
    if best_pure >= 0 && palette[best].is_mix() && best_pure_d - best_d < PREFER_PURE_DE {
        best = best_pure as usize;
    }
    best
}

impl PaletteQuantizer {
    pub fn new(palette: &[super::PrintableColor]) -> Self {
        let palette_lab: Vec<[f32; 3]> =
            palette.iter().map(|entry| srgb_to_lab(entry.rgb)).collect();
        let e = PALETTE_LUT_EDGE as usize;
        let mut lut = vec![0u8; e * e * e];
        for (index, slot) in lut.iter_mut().enumerate() {
            let r = index / (e * e);
            let g = (index / e) % e;
            let b = index % e;
            let rgb = [
                (r as f32 + 0.5) / e as f32,
                (g as f32 + 0.5) / e as f32,
                (b as f32 + 0.5) / e as f32,
            ];
            let lab0 = srgb_to_lab(rgb);
            let best = quantize_lab(lab0, palette, &palette_lab);
            *slot = best as u8;
        }
        Self { lut }
    }

    pub fn quantize(&self, rgb: [f32; 3]) -> i32 {
        let e = PALETTE_LUT_EDGE;
        let channel = |v: f32| ((v * e as f32) as i32).clamp(0, e - 1) as usize;
        let (r, g, b) = (channel(rgb[0]), channel(rgb[1]), channel(rgb[2]));
        i32::from(self.lut[(r * e as usize + g) * e as usize + b])
    }
}
