use super::UsageEdge;
use crate::project_slice::gcode_emit::tool_ordering::NozzleGroup;

/// The four decimal IDs following a Type1 nozzle-change tag (`:1660-1670`).
pub(super) fn nozzle_change_edges(rest: &str, line: u32) -> Option<(UsageEdge, UsageEdge)> {
    let mut fields = rest.split_ascii_whitespace();
    let mut id = |tag: &str| {
        let digits = fields.next()?.strip_prefix(tag)?;
        if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        digits.parse::<i32>().ok()
    };
    let old_filament = id("OF")?;
    let new_filament = id("NF")?;
    let old_nozzle = id("ON")?;
    let new_nozzle = id("NN")?;
    Some((
        UsageEdge {
            filament: old_filament,
            nozzle: old_nozzle,
            line,
        },
        UsageEdge {
            filament: new_filament,
            nozzle: new_nozzle,
            line,
        },
    ))
}

/// `get_valid_extruder_id` (`GCodeProcessor.cpp:2217-2223`) over the retained grouping.
pub(super) fn extruder_of(nozzle: i32, nozzle_group_result: &[NozzleGroup]) -> i32 {
    nozzle_group_result
        .get(nozzle as usize)
        .map_or(0, |group| group.extruder as i32)
}

/// The `istringstream` reads after `T`, `;VT` or `M1020 … S`: a filament id in `0..255`, then
/// the integer after the first later `H`, or -1 without one.
pub(super) fn filament_change(rest: &str) -> Option<(i32, i32)> {
    let (Ok(filament), rest) = stream_int(rest)? else {
        return None;
    };
    if !(0..255).contains(&filament) {
        return None;
    }
    // C++11 stores 0 when no integer follows `H`, and the clamped value on overflow.
    let nozzle = rest.split_once('H').map_or(-1, |(_, after)| {
        stream_int(after).map_or(0, |(id, _)| id.unwrap_or_else(|clamped| clamped))
    });
    Some((filament, nozzle))
}

/// `std::istream >> int`: skips whitespace and reads an optional sign and digits. An
/// out-of-range value fails the extraction and stores the clamped value (`Err`).
fn stream_int(text: &str) -> Option<(Result<i32, i32>, &str)> {
    let text = text.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '\x0b');
    let sign = usize::from(text.starts_with(['+', '-']));
    let digits = text[sign..].bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let end = sign + digits;
    let value = text[..end].parse().map_err(|_| {
        if text.starts_with('-') {
            i32::MIN
        } else {
            i32::MAX
        }
    });
    Some((value, &text[end..]))
}
