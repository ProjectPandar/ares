use std::{cell::Cell, rc::Rc};

use crate::{
    SliceError, project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

fn accepts(flag: &Cell<bool>, value: f64) -> bool {
    // GCodeWriter.cpp:1683–1705 casts the rounded double to int64_t.
    // Non-finite values have no integer representation; do not enter the
    // fixed formatter, and latch the refusal for the current emission.
    let finite = value.is_finite();
    if !finite {
        flag.set(true);
    }
    finite
}

/// The writer builds each layer in memory. Latch conversion failure on this
/// emission's state so callers can discard the layer before its G-code is
/// processed or published.
#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct FeedrateFormatter(Rc<Cell<bool>>);

impl FeedrateFormatter {
    pub(super) fn latch(&self) -> Rc<Cell<bool>> {
        Rc::clone(&self.0)
    }

    #[inline]
    pub(super) fn push(&self, output: &mut Vec<u8>, value: f64) {
        if accepts(&self.0, value) {
            push_fixed(output, value, 3);
        }
    }

    #[inline(always)]
    pub(super) fn write_at(&self, buf: &mut [u8], pos: usize, value: f64) -> usize {
        if accepts(&self.0, value) {
            format_fixed_at(buf, pos, value, 3)
        } else {
            pos
        }
    }

    pub(in crate::project_slice::gcode_emit) fn format(&self, value: f64) -> String {
        if accepts(&self.0, value) {
            fixed_string(value, 3)
        } else {
            String::new()
        }
    }

    pub(in crate::project_slice::gcode_emit) fn check(
        &self,
        traversal: &PreparedPostClassicTraversal,
    ) -> Result<(), SliceError> {
        if !self.0.replace(false) {
            return Ok(());
        }
        Err(SliceError::nonfinite_feedrate(
            &traversal.resolved.views.full,
            traversal.project.first_plate_id(),
        ))
    }
}

/// GCodeFormatter precision for a single writer move. Feedrate always uses three digits.
#[derive(Clone)]
pub(in crate::project_slice::gcode_emit) struct Precision(
    pub(super) bool,
    pub(super) Rc<Cell<bool>>,
);

impl Precision {
    #[inline(always)]
    fn axis_digits(&self) -> usize {
        if self.0 { 4 } else { 3 }
    }

    #[inline(always)]
    fn e_digits(&self) -> usize {
        if self.0 { 6 } else { 5 }
    }

    pub(in crate::project_slice::gcode_emit) fn axis(&self, value: f64) -> String {
        if accepts(&self.1, value) {
            fixed_string(value, self.axis_digits())
        } else {
            String::new()
        }
    }

    #[inline]
    pub(super) fn push_axis(&self, output: &mut Vec<u8>, value: f64) {
        if accepts(&self.1, value) {
            push_fixed(output, value, self.axis_digits());
        }
    }

    #[inline(always)]
    pub(super) fn write_axis_at(&self, buf: &mut [u8], pos: usize, value: f64) -> usize {
        if accepts(&self.1, value) {
            format_fixed_at(buf, pos, value, self.axis_digits())
        } else {
            pos
        }
    }

    pub(super) fn extrusion(&self, value: f64) -> String {
        if accepts(&self.1, value) {
            fixed_string(value, self.e_digits())
        } else {
            String::new()
        }
    }

    #[inline(always)]
    pub(super) fn write_extrusion_at(&self, buf: &mut [u8], pos: usize, value: f64) -> usize {
        if accepts(&self.1, value) {
            format_fixed_at(buf, pos, value, self.e_digits())
        } else {
            pos
        }
    }

    #[inline(always)]
    pub(super) fn quantize_xyz(&self, value: f64) -> f64 {
        if self.0 {
            (value * 10_000.0).round() * 0.0001
        } else {
            (value * 1_000.0).round() * 0.001
        }
    }
}

const DEC_DIGITS: [u8; 200] = *b"0001020304050607080910111213141516171819\
2021222324252627282930313233343536373839\
4041424344454647484950515253545556575859\
6061626364656667686970717273747576777879\
8081828384858687888990919293949596979899";

fn fixed_string(value: f64, precision: usize) -> String {
    let mut buf = [0_u8; 32];
    let len = format_fixed_at(&mut buf, 0, value, precision);
    std::str::from_utf8(&buf[..len])
        .expect("fixed formatter produces ASCII")
        .to_owned()
}

#[inline]
fn push_fixed(output: &mut Vec<u8>, value: f64, precision: usize) {
    let mut buf = [0_u8; 32];
    let len = format_fixed_at(&mut buf, 0, value, precision);
    output.extend_from_slice(&buf[..len]);
}

/// `GCodeFormatter::emit_axis` (GCodeWriter.cpp:1683-1724):
/// `v_int = int64_t(std::round(v * pow_10[digits]))` — round-half-away
/// in the scaled integer domain, strip trailing zeros and leading zero
/// before the decimal point (e.g. `0.5` → `.5`, `-0.5` → `-.5`).
#[inline(always)]
fn format_fixed_at(buf: &mut [u8], mut pos: usize, value: f64, precision: usize) -> usize {
    let (scale, scale_u64) = match precision {
        3 => (1_000.0, 1_000_u64),
        4 => (10_000.0, 10_000_u64),
        5 => (100_000.0, 100_000_u64),
        6 => (1_000_000.0, 1_000_000_u64),
        _ => unreachable!("unsupported G-code precision"),
    };
    let scaled = (value * scale).round();
    let abs_int = (scaled.abs() as i64) as u64;
    if abs_int == 0 {
        buf[pos] = b'0';
        return pos + 1;
    }
    if scaled < 0.0 {
        buf[pos] = b'-';
        pos += 1;
    }
    let int_part = abs_int / scale_u64;
    let frac_part = abs_int % scale_u64;
    if int_part > 0 {
        pos = write_u64_at(buf, pos, int_part);
    }
    if frac_part > 0 {
        buf[pos] = b'.';
        pos += 1;
        let mut end = match precision {
            3 => {
                let d0 = (frac_part / 100) as u8;
                let r = ((frac_part % 100) as usize) * 2;
                buf[pos] = b'0' + d0;
                buf[pos + 1] = DEC_DIGITS[r];
                buf[pos + 2] = DEC_DIGITS[r + 1];
                pos + 3
            }
            4 => {
                let hi = ((frac_part / 100) as usize) * 2;
                let lo = ((frac_part % 100) as usize) * 2;
                buf[pos] = DEC_DIGITS[hi];
                buf[pos + 1] = DEC_DIGITS[hi + 1];
                buf[pos + 2] = DEC_DIGITS[lo];
                buf[pos + 3] = DEC_DIGITS[lo + 1];
                pos + 4
            }
            5 => {
                let d0 = (frac_part / 10_000) as u8;
                let rem = frac_part % 10_000;
                let hi = ((rem / 100) as usize) * 2;
                let lo = ((rem % 100) as usize) * 2;
                buf[pos] = b'0' + d0;
                buf[pos + 1] = DEC_DIGITS[hi];
                buf[pos + 2] = DEC_DIGITS[hi + 1];
                buf[pos + 3] = DEC_DIGITS[lo];
                buf[pos + 4] = DEC_DIGITS[lo + 1];
                pos + 5
            }
            6 => {
                let hi = ((frac_part / 10_000) as usize) * 2;
                let rem = frac_part % 10_000;
                let mid = ((rem / 100) as usize) * 2;
                let lo = ((rem % 100) as usize) * 2;
                buf[pos] = DEC_DIGITS[hi];
                buf[pos + 1] = DEC_DIGITS[hi + 1];
                buf[pos + 2] = DEC_DIGITS[mid];
                buf[pos + 3] = DEC_DIGITS[mid + 1];
                buf[pos + 4] = DEC_DIGITS[lo];
                buf[pos + 5] = DEC_DIGITS[lo + 1];
                pos + 6
            }
            _ => unreachable!(),
        };
        while buf[end - 1] == b'0' {
            end -= 1;
        }
        pos = end;
    }
    pos
}

#[inline(always)]
fn write_u64_at(buf: &mut [u8], pos: usize, val: u64) -> usize {
    if val < 100 {
        if val < 10 {
            buf[pos] = b'0' + val as u8;
            pos + 1
        } else {
            let i = (val as usize) * 2;
            buf[pos] = DEC_DIGITS[i];
            buf[pos + 1] = DEC_DIGITS[i + 1];
            pos + 2
        }
    } else if val < 10_000 {
        let hi = val / 100;
        let lo = ((val % 100) as usize) * 2;
        if hi < 10 {
            buf[pos] = b'0' + hi as u8;
            buf[pos + 1] = DEC_DIGITS[lo];
            buf[pos + 2] = DEC_DIGITS[lo + 1];
            pos + 3
        } else {
            let hi = (hi as usize) * 2;
            buf[pos] = DEC_DIGITS[hi];
            buf[pos + 1] = DEC_DIGITS[hi + 1];
            buf[pos + 2] = DEC_DIGITS[lo];
            buf[pos + 3] = DEC_DIGITS[lo + 1];
            pos + 4
        }
    } else {
        write_u64_large(buf, pos, val)
    }
}

#[cold]
#[inline(never)]
fn write_u64_large(buf: &mut [u8], pos: usize, mut n: u64) -> usize {
    let mut tmp = [0_u8; 20];
    let mut idx = 20;
    while n >= 100 {
        let rem = ((n % 100) as usize) * 2;
        n /= 100;
        idx -= 2;
        tmp[idx] = DEC_DIGITS[rem];
        tmp[idx + 1] = DEC_DIGITS[rem + 1];
    }
    if n >= 10 {
        let rem = (n as usize) * 2;
        idx -= 2;
        tmp[idx] = DEC_DIGITS[rem];
        tmp[idx + 1] = DEC_DIGITS[rem + 1];
    } else {
        idx -= 1;
        tmp[idx] = b'0' + n as u8;
    }
    let count = 20 - idx;
    buf[pos..pos + count].copy_from_slice(&tmp[idx..20]);
    pos + count
}

pub(in crate::project_slice::gcode_emit) use crate::ostream::{ostream, ostream_with_precision};
