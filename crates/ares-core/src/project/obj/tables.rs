//! Lazy OpenCV fixed-point Lab tables (`modules/imgproc/src/color_lab.cpp`).

use std::sync::OnceLock;

pub(super) const LAB_SHIFT: u32 = 12;
pub(super) const LAB_SHIFT2: u32 = 15;
pub(super) const LUT_BASE: i32 = 1 << 14;
pub(super) const MIN_AB_VALUE: i32 = -8145;
const LAB_CBRT_TAB_SIZE_B: usize = 256 * 3 / 2 * (1 << 3);
const INV_GAMMA_TAB_SIZE: usize = 1 << 12;
const AB_TABLE_LEN: usize = (LUT_BASE as usize) * 9 / 4;

pub(super) struct Tables {
    pub(super) gamma: [u16; 256],
    pub(super) cbrt: Vec<u16>,
    pub(super) inv_gamma: Vec<u16>,
    pub(super) lab_to_yf: [[u16; 2]; 256],
    pub(super) ab_to_xz: Vec<i32>,
    pub(super) coeffs_rgb_to_lab: [i32; 9],
    pub(super) coeffs_lab_to_rgb: [i32; 9],
}

fn round_even(value: f64) -> i32 {
    value.round_ties_even() as i32
}

fn apply_gamma(x: f64) -> f64 {
    if x <= 809.0 / 20_000.0 {
        x / (323.0 / 25.0)
    } else {
        ((x + 11.0 / 200.0) / (1.0 + 11.0 / 200.0)).powf(12.0 / 5.0)
    }
}

fn apply_inv_gamma(x: f64) -> f64 {
    if x <= 7827.0 / 2_500_000.0 {
        x * (323.0 / 25.0)
    } else {
        x.powf(5.0 / 12.0) * (1.0 + 11.0 / 200.0) - 11.0 / 200.0
    }
}

pub(super) fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(build_tables)
}

fn build_tables() -> Tables {
    let d65 = [
        f64::from_bits(0x3fee6a22b3892ee8),
        1.0,
        f64::from_bits(0x3ff16b8950763a19),
    ];
    let rgb2xyz = [
        f64::from_bits(0x3fda65a14488c60d),
        f64::from_bits(0x3fd6e297396d0918),
        f64::from_bits(0x3fc71819d2391d58),
        f64::from_bits(0x3fcb38cda6e75ff6),
        f64::from_bits(0x3fe6e297396d0918),
        f64::from_bits(0x3fb279aae6c8f755),
        f64::from_bits(0x3f93cc4ac6cdaf4b),
        f64::from_bits(0x3fbe836eb4e98138),
        f64::from_bits(0x3fee68427418d691),
    ];
    let xyz2rgb = [
        f64::from_bits(0x4009ec804102ff8f),
        f64::from_bits(0xbff8982a9930be0e),
        f64::from_bits(0xbfdfe7ff583a53b9),
        f64::from_bits(0xbfef042528ae74f3),
        f64::from_bits(0x3ffe040f23897204),
        f64::from_bits(0x3fa546d3f9e7b80b),
        f64::from_bits(0x3fac7de5082cf52c),
        f64::from_bits(0xbfca1e14bdfd2631),
        f64::from_bits(0x3ff0eabef06b3786),
    ];
    let mut gamma = [0_u16; 256];
    for (index, slot) in gamma.iter_mut().enumerate() {
        *slot = round_even(2040.0 * apply_gamma(f64::from(index as u32) / 255.0)) as u16;
    }
    let mut cbrt = vec![0_u16; LAB_CBRT_TAB_SIZE_B];
    let threshold = 216.0_f64 / 24_389.0;
    let scale = 841.0_f64 / 108.0;
    let bias = 16.0_f64 / 116.0;
    for (index, slot) in cbrt.iter_mut().enumerate() {
        let x = index as f64 / 2040.0;
        let f = if x < threshold {
            x * scale + bias
        } else {
            x.cbrt()
        };
        *slot = round_even(32_768.0 * f) as u16;
    }
    let mut inv_gamma = vec![0_u16; INV_GAMMA_TAB_SIZE];
    for (index, slot) in inv_gamma.iter_mut().enumerate() {
        *slot = round_even(255.0 * apply_inv_gamma(index as f64 / 4096.0)) as u16;
    }
    let mut lab_to_yf = [[0_u16; 2]; 256];
    for (index, slot) in lab_to_yf.iter_mut().enumerate() {
        let i = index as i32;
        let (y, ify) = if i <= 20 {
            let y = f64::from(LUT_BASE) * f64::from(i) * 180.0 / (17.0 * 24_389.0);
            let ify =
                f64::from(LUT_BASE) * (16.0 / 116.0 + f64::from(i) * 5.0 / (3.0 * 17.0 * 29.0));
            (round_even(y), round_even(ify))
        } else {
            let fy = f64::from(i) * 100.0 * f64::from(LUT_BASE) / (255.0 * 116.0)
                + f64::from(16 * LUT_BASE) / 116.0;
            let y = fy * fy * fy / (f64::from(LUT_BASE) * f64::from(LUT_BASE));
            (round_even(y), round_even(fy))
        };
        *slot = [y as u16, ify as u16];
    }
    let mut ab_to_xz = vec![0_i32; AB_TABLE_LEN];
    for i in MIN_AB_VALUE..(MIN_AB_VALUE + AB_TABLE_LEN as i32) {
        let value = if i <= 3390 {
            i * 108 / 841 - LUT_BASE * 16 / 116 * 108 / 841
        } else {
            let square = i64::from(i) * i64::from(i);
            ((square / i64::from(LUT_BASE) * i64::from(i)) / i64::from(LUT_BASE)) as i32
        };
        ab_to_xz[(i - MIN_AB_VALUE) as usize] = value;
    }
    let mut coeffs_rgb_to_lab = [0_i32; 9];
    for i in 0..3 {
        let c = [rgb2xyz[i * 3], rgb2xyz[i * 3 + 1], rgb2xyz[i * 3 + 2]];
        coeffs_rgb_to_lab[i * 3 + 2] = round_even(4096.0 * c[0] / d65[i]);
        coeffs_rgb_to_lab[i * 3 + 1] = round_even(4096.0 * c[1] / d65[i]);
        coeffs_rgb_to_lab[i * 3] = round_even(4096.0 * c[2] / d65[i]);
    }
    let mut coeffs_lab_to_rgb = [0_i32; 9];
    for i in 0..3 {
        coeffs_lab_to_rgb[i] = round_even(4096.0 * xyz2rgb[i] * d65[i]);
        coeffs_lab_to_rgb[i + 3] = round_even(4096.0 * xyz2rgb[i + 3] * d65[i]);
        coeffs_lab_to_rgb[i + 6] = round_even(4096.0 * xyz2rgb[i + 6] * d65[i]);
    }
    Tables {
        gamma,
        cbrt,
        inv_gamma,
        lab_to_yf,
        ab_to_xz,
        coeffs_rgb_to_lab,
        coeffs_lab_to_rgb,
    }
}
