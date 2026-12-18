// Copyright (c) 2017-2026, Arm Limited.
// SPDX-License-Identifier: MIT
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.

//! Arm optimized-routines `math/{expf.c,exp2f_data.c}` at
//! `20859d3fd9e797dde592c489c8ef7d383f778620`, for binary32 arguments.

const TABLE: [u64; 32] = [
    0x3ff0_0000_0000_0000,
    0x3fef_d9b0_d315_8574,
    0x3fef_b558_6cf9_890f,
    0x3fef_9301_d012_5b51,
    0x3fef_72b8_3c7d_517b,
    0x3fef_5487_3168_b9aa,
    0x3fef_387a_6e75_6238,
    0x3fef_1e9d_f51f_dee1,
    0x3fef_06fe_0a31_b715,
    0x3fee_f1a7_373a_a9cb,
    0x3fee_dea6_4c12_3422,
    0x3fee_ce08_6061_892d,
    0x3fee_bfda_d536_2a27,
    0x3fee_b42b_569d_4f82,
    0x3fee_ab07_dd48_5429,
    0x3fee_a47e_b03a_5585,
    0x3fee_a09e_667f_3bcd,
    0x3fee_9f75_e8ec_5f74,
    0x3fee_a114_73eb_0187,
    0x3fee_a589_994c_ce13,
    0x3fee_ace5_422a_a0db,
    0x3fee_b737_b0cd_c5e5,
    0x3fee_c491_82a3_f090,
    0x3fee_d503_b23e_255d,
    0x3fee_e89f_995a_d3ad,
    0x3fee_ff76_f2fb_5e47,
    0x3fef_199b_dd85_529c,
    0x3fef_3720_dcef_9069,
    0x3fef_5818_dcfb_a487,
    0x3fef_7c97_337b_9b5f,
    0x3fef_a4af_a2a4_90da,
    0x3fef_d076_5b6e_4540,
];
const SHIFT: f64 = f64::from_bits(0x4338_0000_0000_0000);
const INV_LN2_SCALED: f64 = f64::from_bits(0x4047_1547_652b_82fe);
const POLY_SCALED: [f64; 3] = [
    f64::from_bits(0x3ebc_6af8_4b91_2394),
    f64::from_bits(0x3f2e_bfce_50fa_c4f3),
    f64::from_bits(0x3f96_2e42_ff0c_52d6),
];
const LOG_MAX: f32 = f32::from_bits(0x42b1_7217);
const LOG_MIN: f32 = f32::from_bits(0xc2cf_f1b4);
const LOG_MAY_UFLOW: f32 = f32::from_bits(0xc2ce_8ecf);

pub(crate) fn exp(x: f32) -> f32 {
    let bits = x.to_bits();
    let abstop = (bits >> 20) & 0x7ff;
    if abstop >= (88.0_f32.to_bits() >> 20) {
        if bits == (-f32::INFINITY).to_bits() {
            return 0.0;
        }
        if abstop >= (f32::INFINITY.to_bits() >> 20) {
            return x + x;
        }
        if x > LOG_MAX {
            return f32::INFINITY;
        }
        if x < LOG_MIN {
            return 0.0;
        }
        if x < LOG_MAY_UFLOW {
            return f32::from_bits(1);
        }
    }

    let xd = f64::from(x);
    let kd_biased = INV_LN2_SCALED.mul_add(xd, SHIFT);
    let ki = kd_biased.to_bits();
    let kd = kd_biased - SHIFT;
    let r = INV_LN2_SCALED.mul_add(xd, -kd);
    let mut t = TABLE[(ki & 31) as usize];
    t = t.wrapping_add(ki << 47);
    let s = f64::from_bits(t);
    let z = POLY_SCALED[0].mul_add(r, POLY_SCALED[1]);
    let r2 = r * r;
    let y = r.mul_add(POLY_SCALED[2], 1.0);
    let y = z.mul_add(r2, y);
    (y * s) as f32
}
