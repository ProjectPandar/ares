//! Helpers extracted from `gcode_emit.rs` — avoid-crossing boundary
//! cache, trailing-position scan, and the layer-end timelapse append.

use crate::SliceError;
use crate::geometry::ExPolygon;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

use super::{motion, timelapse};

/// The Z of the last G0/G1 move in the emitted prefix — what the
/// `GCodeWriter`'s Z position would be after emitting the same g-code
/// (feeds the `change_layer` `will_move_z` gate).
/// The avoid-crossing boundary covers every object's slices at the layer's
/// slice_z (`Layer::lslices`, `AvoidCrossingPerimeters.cpp:1100`): copies
/// of one source object are separate traversal objects here, but one
/// PrintObject upstream — their islands union into one boundary. The
/// cache holds one union per layer_index (all copies share the layout).
/// The avoid-crossing boundary covers every copy of the print object at
/// the layer's slice_z (`Layer::lslices`,
/// `AvoidCrossingPerimeters.cpp:1100`): copies of one source object are
/// separate traversal objects here, but one PrintObject upstream — their
/// islands union into one boundary. The cache is keyed by the source
/// object and layer index; distinct source objects never share a union.
pub(super) fn layer_boundary_slices_rc(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    layer_index: usize,
    cache: &mut std::collections::HashMap<(usize, usize), std::rc::Rc<[ExPolygon]>>,
) -> std::rc::Rc<[ExPolygon]> {
    let (source_object_index, _) = traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object
        .identity();
    let Some(record) = traversal.objects[object_index]
        .records
        .get(layer_index)
        .and_then(Option::as_ref)
    else {
        return std::rc::Rc::from(
            traversal.objects[object_index]
                .slices(layer_index)
                .unwrap_or(&[]),
        );
    };
    let _ = record;
    cache
        .entry((source_object_index, layer_index))
        .or_insert_with(|| {
            // `Layer::lslices` carries the xy-compensated surfaces
            // (`PrintObjectSlice.cpp` applies `xy_contour_compensation`
            // upstream); the volume-level `occurrence_slices` are
            // uncompensated and would inflate the avoid-crossing
            // boundary by the compensation amount.
            let all = traversal.objects[object_index]
                .slices(layer_index)
                .unwrap_or(&[])
                .to_vec();
            std::rc::Rc::from(crate::geometry::union_expolygons(&all, &[]).unwrap_or_default())
        })
        .clone()
}

/// The final XY the start g-code left the nozzle at — mirrors
/// `GCodeWriter::m_pos.head<2>()` after the start g-code renders. X
/// and Y words apply independently (a move may update only one).
pub(super) fn trailing_gcode_xy(output: &[u8]) -> Option<(f64, f64)> {
    let text = std::str::from_utf8(output).ok()?;
    let mut x = None;
    let mut y = None;
    for line in text.lines() {
        let code = line.split(';').next()?.trim();
        let command = code.split_whitespace().next()?;
        if !matches!(command, "G0" | "G1") {
            continue;
        }
        for word in code.split_whitespace() {
            if let Some(value) = word.strip_prefix('X') {
                x = value.parse::<f64>().ok();
            } else if let Some(value) = word.strip_prefix('Y') {
                y = value.parse::<f64>().ok();
            }
        }
    }
    match (x, y) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    }
}

pub(super) fn append_layer_end_timelapse(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    inserted: bool,
    traditional: bool,
    context: timelapse::Context<'_>,
) -> Result<(), SliceError> {
    if inserted || state.has_insert_timelapse_gcode {
        return Ok(());
    }
    if traditional {
        // GCode.cpp:8208–8221. Remember the first unsupported layer-end fallback.
        let views = &context.traversal.resolved.views;
        state.traditional_timelapse_unsupported |= views.full.process.print.timelapse_type
            == crate::ProcessTimelapseType::Traditional
            && (views.runtime_gcode.printer_structure == crate::PrinterStructure::I3
                || (views.full.project.print.nozzle_diameter.0.len() == 2
                    && state.extruder_selected
                    && state.print_wide_head() != state.most_used_extruder));
        // `GCode.cpp:5538-5546` `add_object_change_labels`: pending
        // object-end labels flush before the layer-end template. When the
        // mid-layer insert already ran, the tail block is skipped
        // (`!has_insert_timelapse_gcode`, `GCode.cpp:5534`) and the flush
        // belongs to the next layer's `change_layer`
        // (`GCode.cpp:5699`, boundary.rs `append_exclude_end`).
        motion::append_exclude_end(output, state);
    }
    // Only the traditional path emits timelapse at layer end
    // (`GCode.cpp:5264-5300`). BBL renders it inside the next layer's
    // CHANGE_LAYER block (`GCode.cpp:5205-5210`); non-BBL non-traditional
    // already emitted it in the layer-change template
    // (`GCode.cpp:4667-4676`).
    if !traditional {
        return Ok(());
    }
    timelapse::append_and_track(output, state, context)
}

/// `GCodeWriter`/`GCodeProcessor` float formatting matching default C++
/// `std::ostringstream` (precision 6 `%g`): fixed-point for post-rounding
/// base-10 exponents in `-4..=5`, scientific notation (`e±dd`) outside that
/// range, with trailing fractional zeros and decimal point trimmed.
pub(in crate::project_slice) fn format_processor_float(value: f64) -> String {
    let mut out = Vec::with_capacity(16);
    push_processor_float(&mut out, value);
    // SAFETY: `push_processor_float` only emits ASCII digits, '-', '+', '.', and 'e'.
    String::from_utf8(out).expect("processor float is ASCII")
}

#[inline]
pub(in crate::project_slice) fn push_processor_float(output: &mut Vec<u8>, value: f64) {
    if value == 0.0 {
        output.push(b'0');
        return;
    }
    if !value.is_finite() {
        let _ = std::io::Write::write_fmt(output, format_args!("{value}"));
        return;
    }
    if value.is_sign_negative() {
        output.push(b'-');
    }
    let mut scratch = [0u8; 24];
    let mut cursor = std::io::Cursor::new(&mut scratch[..]);
    let _ = std::io::Write::write_fmt(&mut cursor, format_args!("{:.5e}", value.abs()));
    let len = cursor.position() as usize;
    let formatted = &scratch[..len];
    let exp_pos = formatted
        .iter()
        .position(|&byte| byte == b'e')
        .expect("scientific float contains exponent");
    let exp = parse_exponent(&formatted[exp_pos + 1..]);
    let digits = [
        formatted[0],
        formatted[2],
        formatted[3],
        formatted[4],
        formatted[5],
        formatted[6],
    ];
    let mut sig_len = 6usize;
    while sig_len > 1 && digits[sig_len - 1] == b'0' {
        sig_len -= 1;
    }
    if !(-4..=5).contains(&exp) {
        output.push(digits[0]);
        if sig_len > 1 {
            output.push(b'.');
            output.extend_from_slice(&digits[1..sig_len]);
        }
        output.push(b'e');
        let abs_exp = exp.unsigned_abs();
        output.push(if exp < 0 { b'-' } else { b'+' });
        if abs_exp < 10 {
            output.push(b'0');
        }
        let _ = std::io::Write::write_fmt(output, format_args!("{abs_exp}"));
    } else if exp < 0 {
        output.extend_from_slice(b"0.");
        for _ in 0..(-exp - 1) {
            output.push(b'0');
        }
        output.extend_from_slice(&digits[..sig_len]);
    } else {
        let int_len = (exp + 1) as usize;
        output.extend_from_slice(&digits[..int_len]);
        if sig_len > int_len {
            output.push(b'.');
            output.extend_from_slice(&digits[int_len..sig_len]);
        }
    }
}

fn parse_exponent(bytes: &[u8]) -> i32 {
    let (neg, rest) = match bytes.first() {
        Some(b'-') => (true, &bytes[1..]),
        Some(b'+') => (false, &bytes[1..]),
        _ => (false, bytes),
    };
    let mut acc = 0i32;
    for &byte in rest {
        acc = acc * 10 + i32::from(byte - b'0');
    }
    if neg { -acc } else { acc }
}

const POW10: [f64; 16] = [
    1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
];

/// Exact IEEE-754 decimal `f64` parser for standard fixed-point G-code words
/// (`<= 15` digits with optional `-` and `.`), falling back to `str::parse::<f64>()`
/// for longer literals, scientific notation, or special values.
#[inline(always)]
pub(super) fn parse_f64_fast(bytes: &[u8], allow_leading_plus: bool) -> Option<f64> {
    let first = *bytes.first()?;
    let (negative, rem) = if first == b'-' {
        (true, &bytes[1..])
    } else if first == b'+' {
        if !allow_leading_plus {
            return None;
        }
        (false, &bytes[1..])
    } else {
        (false, bytes)
    };
    let len = rem.len();
    if len == 0 || len > 16 {
        return if len == 0 {
            None
        } else {
            parse_f64_slow(bytes)
        };
    }
    let mut mantissa: u64 = 0;
    let mut digits: usize = 0;
    let mut seen_dot = false;
    let mut frac: usize = 0;
    for &b in rem {
        let d = b.wrapping_sub(b'0');
        if d < 10 {
            mantissa = mantissa * 10 + u64::from(d);
            digits += 1;
            frac += usize::from(seen_dot);
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
        } else {
            return parse_f64_slow(bytes);
        }
    }
    if digits == 0 {
        return None;
    }
    if digits <= 15 {
        let val = if frac == 0 {
            mantissa as f64
        } else {
            (mantissa as f64) / POW10[frac]
        };
        return Some(if negative { -val } else { val });
    }
    parse_f64_slow(bytes)
}

#[cold]
#[inline(never)]
fn parse_f64_slow(bytes: &[u8]) -> Option<f64> {
    let text = std::str::from_utf8(bytes).ok()?;
    if let Ok(value) = text.parse::<f64>() {
        return Some(value);
    }
    // `GCodeReader.cpp:94` (`fast_float::from_chars`) and `CoolingBuffer.cpp:408`
    // (`atof_decimal_point`): accept IEEE `nan(char-seq)` payloads.
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (name, payload) = unsigned.split_once('(')?;
    (name.eq_ignore_ascii_case("nan")
        && payload.strip_suffix(')').is_some_and(|inner| {
            inner
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        }))
    .then_some(f64::NAN)
}

/// Safe 64-bit SWAR single-byte search (`memchr` equivalent without external deps).
#[inline]
pub(super) fn find_byte(bytes: &[u8], needle: u8) -> Option<usize> {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    let mask = u64::from(needle) * LO;
    let (chunks, remainder) = bytes.as_chunks::<8>();
    let mut offset = 0;
    for chunk in chunks {
        let word = u64::from_le_bytes(*chunk) ^ mask;
        let hits = word.wrapping_sub(LO) & !word & HI;
        if hits != 0 {
            return Some(offset + (hits.trailing_zeros() as usize >> 3));
        }
        offset += 8;
    }
    for (i, &b) in remainder.iter().enumerate() {
        if b == needle {
            return Some(offset + i);
        }
    }
    None
}
