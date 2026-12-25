//! Role requests resolve against the flushing LayerResult's id and baseline.

mod commands;

use commands::SetToolContext;

use super::super::emit_helpers::find_byte;
use super::{CoolingState, PART_FAN_MARKER, ROLE_FAN_MARKER_PREFIX, bridge_requests::Requests};

const FORCE_RESUME_FAN: &str = ";_FORCE_RESUME_FAN_SPEED\n";
const BELT_BAND_START: &str = ";__ARES_ROLE_FAN_BELT_BAND_START__\n";
const BELT_BAND_END: &str = ";__ARES_ROLE_FAN_BELT_BAND_END__\n";
const BELT_FAN_CARRY: &str = ";__ARES_ROLE_FAN_BELT_CARRY__\n";

pub(in crate::project_slice::gcode_emit) fn mark_belt_extrusion(
    output: &mut Vec<u8>,
    in_band: bool,
) {
    output.extend_from_slice(if in_band {
        BELT_BAND_START.as_bytes()
    } else {
        BELT_BAND_END.as_bytes()
    });
}

pub(super) fn mark_belt_fan_carry(layer: &mut Vec<u8>) {
    // CoolingBuffer.cpp reapplies the retained gate after processing the
    // first parsed command, even when the layer's new baseline is nonzero.
    let mut end = 0;
    for line in layer.split_inclusive(|&byte| byte == b'\n') {
        end += line.len();
        if [b"G0 ".as_slice(), b"G1 ", b"G2 ", b"G3 ", b"G92 "]
            .iter()
            .any(|prefix| line.starts_with(prefix))
        {
            layer.splice(end..end, BELT_FAN_CARRY.bytes());
            break;
        }
    }
}

/// The flushing layer's fan context: computed baseline speed, layer id and
/// the buffered tool id (`CoolingBuffer`'s `m_current_extruder`).
pub(super) struct RoleFanContext {
    pub(super) baseline: u8,
    pub(super) layer_index: usize,
    /// Tool active at the start of the flushed span
    /// (`CoolingBuffer.cpp:824` initial `change_extruder_set_fan`).
    pub(super) tool: usize,
    /// Adjusted layer time used to evaluate a ramp for a mid-layer
    /// tool change (`CoolingBuffer.cpp:840-850`).
    pub(super) layer_time: f64,
    pub(super) has_mid_layer_toolchange: bool,
}

impl CoolingState {
    pub(super) fn stream_layer_with_fans(
        &mut self,
        layer: &[u8],
        output: &mut Vec<u8>,
        part_fan_replacement: &[u8],
        context: RoleFanContext,
    ) {
        let RoleFanContext {
            mut baseline,
            layer_index,
            mut tool,
            layer_time,
            has_mid_layer_toolchange,
        } = context;
        let mut layer_open = layer_index >= self.ramp(tool).close_fan_first_layers() as usize;
        let mut initial_override = self.ramp(tool).initial_layer_override(layer_index);
        let mut bridge_requests = Requests::default();
        bridge_requests.change_tool(self, tool, layer_index, baseline);
        let mut support_speed = None;
        let mut ironing_speed = None;
        let mut part_fan_replacement = Some(part_fan_replacement);
        output.reserve(layer.len() + part_fan_replacement.map_or(0, <[u8]>::len));

        if !has_mid_layer_toolchange {
            let mut plain_start = 0;
            let mut search = 0;
            while let Some((marker_abs, line_end)) = next_role_fan_marker(layer, search) {
                flush_plain(output, layer, plain_start, marker_abs);
                plain_start = line_end;
                search = line_end;
                self.emit_fan_marker(
                    (output, &mut part_fan_replacement),
                    &layer[marker_abs..line_end],
                    (layer_open, initial_override, baseline),
                    (&mut bridge_requests, &mut support_speed, &mut ironing_speed),
                );
            }
            flush_plain(output, layer, plain_start, layer.len());
            return;
        }

        let prefix = self.feedrate.toolchange_prefix().as_bytes();
        let tool_bound = self.feedrate.tool_bound();
        let mut plain_start = 0;
        let mut cursor = 0;
        while cursor < layer.len() {
            let line_start = cursor;
            let line_end = find_byte(&layer[cursor..], b'\n')
                .map_or(layer.len(), |offset| cursor + offset + 1);
            cursor = line_end;
            let line = &layer[line_start..line_end];

            if line == PART_FAN_MARKER {
                flush_plain(output, layer, plain_start, line_start);
                output.extend_from_slice(part_fan_replacement.take().unwrap_or_default());
                plain_start = line_end;
                continue;
            }
            if !prefix.is_empty()
                && line.first() == prefix.first()
                && let Some(new_tool) = match_set_tool(line, prefix, tool, tool_bound)
            {
                flush_plain(output, layer, plain_start, line_start);
                tool = new_tool;
                self.hybrid.fan(tool);
                layer_open = layer_index >= self.ramp(tool).close_fan_first_layers() as usize;
                initial_override = self.ramp(tool).initial_layer_override(layer_index);
                let (replacement, part_speed) = self.set_tool_fan(
                    SetToolContext {
                        layer_index,
                        layer_time,
                        baseline,
                        layer_open,
                    },
                    tool,
                );
                baseline = part_speed;
                bridge_requests.change_tool(self, tool, layer_index, baseline);
                output.extend_from_slice(&replacement);
                output.extend_from_slice(line);
                self.reapply_belt_fan(output);
                plain_start = line_end;
                continue;
            }
            let Some(marker_pos) = find_marker_start(line) else {
                continue;
            };
            flush_plain(output, layer, plain_start, line_start + marker_pos);
            plain_start = line_end;
            self.emit_fan_marker(
                (output, &mut part_fan_replacement),
                &line[marker_pos..],
                (layer_open, initial_override, baseline),
                (&mut bridge_requests, &mut support_speed, &mut ironing_speed),
            );
        }
        flush_plain(output, layer, plain_start, layer.len());
    }

    fn emit_fan_marker(
        &mut self,
        (output, part_fan_replacement): (&mut Vec<u8>, &mut Option<&[u8]>),
        marker_bytes: &[u8],
        (layer_open, initial_override, baseline): (bool, Option<u8>, u8),
        (bridge_requests, support_speed, ironing_speed): (
            &mut Requests,
            &mut Option<u8>,
            &mut Option<u8>,
        ),
    ) {
        if marker_bytes == PART_FAN_MARKER {
            output.extend_from_slice(part_fan_replacement.take().unwrap_or_default());
            return;
        }
        let marker = std::str::from_utf8(marker_bytes).unwrap();
        if matches!(marker, BELT_BAND_START | BELT_BAND_END | BELT_FAN_CARRY) {
            self.belt_fan_off = match marker {
                BELT_BAND_START => true,
                BELT_BAND_END => false,
                _ => self.belt_fan_off,
            };
            let target = initial_override
                .or_else(|| bridge_requests.speed())
                .or(*support_speed)
                .or(*ironing_speed)
                .unwrap_or(baseline);
            output.extend_from_slice(&self.set_gated_part_fan(target));
            return;
        }
        if marker == FORCE_RESUME_FAN {
            let has_request = bridge_requests.speed().is_some()
                || support_speed.is_some()
                || ironing_speed.is_some();
            output.extend_from_slice(&self.resume_fan_commands(has_request));
            return;
        }
        let support_value = marker
            .strip_prefix(";__ARES_ROLE_FAN_SUPPORT_INTERFACE_")
            .and_then(|value| value.strip_suffix("__\n"));
        if support_value == Some("END") && support_speed.is_none() {
            // CoolingBuffer.cpp:875 leaves an inactive END as an ordinary line.
            output.extend_from_slice(b";_SUPP_INTERFACE_FAN_END\n");
            return;
        }
        let ironing_value = marker
            .strip_prefix(";__ARES_ROLE_FAN_IRONING_")
            .and_then(|value| value.strip_suffix("__\n"));
        // CoolingBuffer.cpp:885 consumes even an inactive ironing END.
        let ironing_end = ironing_value == Some("END");
        let role_controls = layer_open && initial_override.is_none();
        let emit = if let Some(emit) = bridge_requests.update(marker) {
            emit
        } else if let Some(value) = ironing_value {
            let was_active = ironing_speed.is_some();
            *ironing_speed = (!ironing_end && role_controls).then(|| value.parse::<u8>().unwrap());
            ironing_end || (!was_active && ironing_speed.is_some())
        } else if let Some(value) = support_value {
            let was_active = support_speed.is_some();
            *support_speed =
                (value != "END" && role_controls).then(|| value.parse::<u8>().unwrap());
            layer_open && was_active != support_speed.is_some()
        } else {
            unreachable!("unknown role fan marker: {marker:?}");
        };
        let target = initial_override
            .or_else(|| bridge_requests.speed())
            .or(*support_speed)
            .or(*ironing_speed)
            .unwrap_or(baseline);
        if emit {
            output.extend_from_slice(&self.set_gated_part_fan(target));
        }
    }
}

#[inline]
fn next_role_fan_marker(layer: &[u8], mut search: usize) -> Option<(usize, usize)> {
    while let Some(rel) = find_byte(&layer[search..], b'_') {
        let u_pos = search + rel;
        if u_pos > 0 && layer[u_pos - 1] == b';' {
            let marker_abs = u_pos - 1;
            let line_end =
                find_byte(&layer[u_pos + 1..], b'\n').map_or(layer.len(), |off| u_pos + 2 + off);
            let marker_bytes = &layer[marker_abs..line_end];
            if marker_bytes == PART_FAN_MARKER
                || marker_bytes.starts_with(ROLE_FAN_MARKER_PREFIX.as_bytes())
                || marker_bytes == FORCE_RESUME_FAN.as_bytes()
            {
                return Some((marker_abs, line_end));
            }
        }
        search = u_pos + 1;
    }
    None
}

#[inline]
fn flush_plain(output: &mut Vec<u8>, layer: &[u8], plain_start: usize, end: usize) {
    if plain_start < end {
        output.extend_from_slice(&layer[plain_start..end]);
    }
}

/// Matches a `T<tool>`-style toolchange line whose parsed tool differs from
/// `current` — the `TYPE_SET_TOOL` gate in `CoolingBuffer.cpp:506-510` /
/// `840-850` (`tool < tool_map.len()`, `tool != current`).
fn match_set_tool(line: &[u8], prefix: &[u8], current: usize, tool_bound: usize) -> Option<usize> {
    let digits = line.strip_prefix(prefix)?;
    let length = digits.iter().take_while(|b| b.is_ascii_digit()).count();
    if length == 0 {
        return None;
    }
    let tool = std::str::from_utf8(&digits[..length])
        .unwrap()
        .parse::<usize>()
        .ok()?;
    (tool < tool_bound && tool != current).then_some(tool)
}

/// A line that stands for one of upstream's own cooling markers, unlike the
/// part-fan and belt-carry placeholders.
pub(super) fn is_native_fan_marker(line: &[u8]) -> bool {
    line == FORCE_RESUME_FAN.as_bytes()
        || line.starts_with(ROLE_FAN_MARKER_PREFIX.as_bytes()) && line != BELT_FAN_CARRY.as_bytes()
}

/// Finds the first cooling marker (`PART_FAN_MARKER`, `ROLE_FAN_MARKER_PREFIX`,
/// or `FORCE_RESUME_FAN`) within a single `\n`-terminated line.
pub(super) fn find_marker_start(line: &[u8]) -> Option<usize> {
    let mut offset = 0;
    while let Some(rel) = find_byte(&line[offset..], b'_') {
        let u_pos = offset + rel;
        if u_pos > 0 && line[u_pos - 1] == b';' {
            let pos = u_pos - 1;
            let tail = &line[pos..];
            if tail == PART_FAN_MARKER
                || tail.starts_with(ROLE_FAN_MARKER_PREFIX.as_bytes())
                || tail == FORCE_RESUME_FAN.as_bytes()
            {
                return Some(pos);
            }
        }
        offset = u_pos + 1;
    }
    None
}
