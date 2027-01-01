//! CIELAB conversion and CIEDE2000 (`TextureToColor/ColorUtils.cpp:289-696`).

use crate::scalar_math::{atan2_f64, cos_f64, sin_f64};

pub(super) type Lab = [f64; 3];

const D65_WHITE: [f64; 3] = [0.95047, 1.0, 1.08883];

pub(super) fn rgb_to_xyz(rgb: [u8; 3]) -> [f64; 3] {
    let gamma = |v: f64| {
        let v = v / 255.0;
        if v > 0.04045 {
            ((v + 0.055) / 1.055).powf(2.4)
        } else {
            v / 12.92
        }
    };
    let [r, g, b] = rgb.map(f64::from);
    let r = gamma(r);
    let g = gamma(g);
    let b = gamma(b);
    [
        r * 0.4124564 + g * 0.3575761 + b * 0.1804375,
        r * 0.2126729 + g * 0.7151522 + b * 0.0721750,
        r * 0.0193339 + g * 0.1191920 + b * 0.9503041,
    ]
}

pub(super) fn xyz_to_lab(xyz: [f64; 3]) -> Lab {
    let f = |t: f64| {
        let delta = 6.0 / 29.0;
        if t > delta * delta * delta {
            t.cbrt()
        } else {
            t / (3.0 * delta * delta) + 4.0 / 29.0
        }
    };
    let fx = f(xyz[0] / D65_WHITE[0]);
    let fy = f(xyz[1] / D65_WHITE[1]);
    let fz = f(xyz[2] / D65_WHITE[2]);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

pub(super) fn rgb_to_lab(rgb: [u8; 3]) -> Lab {
    xyz_to_lab(rgb_to_xyz(rgb))
}

pub(super) fn lab_to_rgb(lab: Lab) -> [u8; 3] {
    let delta = 6.0 / 29.0;
    let delta2x3 = 3.0 * delta * delta;
    let fy = (lab[0] + 16.0) / 116.0;
    let fx = lab[1] / 500.0 + fy;
    let fz = fy - lab[2] / 200.0;
    let f = |v: f64| {
        if v > delta {
            v * v * v
        } else {
            delta2x3 * (v - 4.0 / 29.0)
        }
    };
    let x = D65_WHITE[0] * f(fx);
    let y = D65_WHITE[1] * f(fy);
    let z = D65_WHITE[2] * f(fz);
    let r_lin = 3.2404542 * x - 1.5371385 * y - 0.4985314 * z;
    let g_lin = -0.9692660 * x + 1.8760108 * y + 0.0415560 * z;
    let b_lin = 0.0556434 * x - 0.2040259 * y + 1.0572252 * z;
    let inverse_gamma = |v: f64| {
        let v = v.max(0.0);
        if v <= 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    };
    let quantize = |v: f64| (inverse_gamma(v) * 255.0).round().clamp(0.0, 255.0) as u8;
    [quantize(r_lin), quantize(g_lin), quantize(b_lin)]
}

pub(super) fn ciede2000(lab1: Lab, lab2: Lab) -> f64 {
    let [l1, a1, b1] = lab1;
    let [l2, a2, b2] = lab2;
    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let c_avg = (c1 + c2) / 2.0;
    let c7 = c_avg * c_avg * c_avg * c_avg * c_avg * c_avg * c_avg;
    let g = 0.5 * (1.0 - (c7 / (c7 + 6103515625.0)).sqrt());
    let a1p = (1.0 + g) * a1;
    let a2p = (1.0 + g) * a2;
    let c1p = (a1p * a1p + b1 * b1).sqrt();
    let c2p = (a2p * a2p + b2 * b2).sqrt();
    let c_prime_avg = (c1p + c2p) / 2.0;
    let mut h1p = atan2_f64(b1, a1p);
    let mut h2p = atan2_f64(b2, a2p);
    let tau = std::f64::consts::TAU;
    let pi = std::f64::consts::PI;
    if h1p < 0.0 {
        h1p += tau;
    }
    if h2p < 0.0 {
        h2p += tau;
    }
    let dh_prime = if (h1p - h2p).abs() <= pi {
        h2p - h1p
    } else if h2p <= h1p {
        h2p - h1p + tau
    } else {
        h2p - h1p - tau
    };
    let dh = 2.0 * (c1p * c2p).sqrt() * sin_f64(dh_prime / 2.0);
    let dl = l2 - l1;
    let dc = c2p - c1p;
    let h_prime_avg = if (h1p - h2p).abs() > pi {
        (h1p + h2p + tau) / 2.0
    } else {
        (h1p + h2p) / 2.0
    };
    let t = 1.0 - 0.17 * cos_f64(h_prime_avg - pi / 6.0)
        + 0.24 * cos_f64(2.0 * h_prime_avg)
        + 0.32 * cos_f64(3.0 * h_prime_avg + pi / 30.0)
        - 0.20 * cos_f64(4.0 * h_prime_avg - 3.0 * pi / 6.0);
    let h_prime_avg_deg = h_prime_avg * 180.0 / pi;
    let cpa7 = c_prime_avg.powf(7.0);
    let r = -2.0
        * (cpa7 / (cpa7 + 6103515625.0)).sqrt()
        * sin_f64(60.0 * pi / 180.0 * (-((h_prime_avg_deg - 275.0) / 25.0).powf(2.0)).exp());
    let l_prime_avg = (l1 + l2) / 2.0;
    let sl = 1.0
        + 0.015 * (l_prime_avg - 50.0).powf(2.0) / (20.0 + (l_prime_avg - 50.0).powf(2.0)).sqrt();
    let sc = 1.0 + 0.045 * c_prime_avg;
    let sh = 1.0 + 0.015 * c_prime_avg * t;
    ((dl / sl).powf(2.0) + (dc / sc).powf(2.0) + (dh / sh).powf(2.0) + r * (dc / sc) * (dh / sh))
        .sqrt()
}

pub(crate) fn calc_rgb_color_difference_by_ciede2000(rgb1: [u8; 3], rgb2: [u8; 3]) -> f64 {
    ciede2000(rgb_to_lab(rgb1), rgb_to_lab(rgb2))
}
