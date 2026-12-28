mod bridge_requests;
mod feedrate;
mod initialize;
mod markers;
mod role_fans;

pub(super) use feedrate::ResetToolState;
pub(super) use role_fans::mark_belt_extrusion;

use markers::strip_pressure_markers;

use crate::SliceError;
use crate::options::PartCoolingFanRamp;

pub(crate) const PART_FAN_MARKER: &[u8] = b";__ARES_PART_FAN_STATE__\n";
const ROLE_FAN_MARKER_PREFIX: &str = ";__ARES_ROLE_FAN_";

pub(super) enum DeferredRoleFan {
    Overhang(bool),
    InternalBridge(bool),
    SupportInterface(bool),
    Ironing(bool),
}

pub(super) fn append_deferred_role_fan(output: &mut Vec<u8>, target: DeferredRoleFan) {
    output.extend_from_slice(ROLE_FAN_MARKER_PREFIX.as_bytes());
    match target {
        DeferredRoleFan::Overhang(true) => output.extend_from_slice(b"OVERHANG_START__\n"),
        DeferredRoleFan::Overhang(false) => output.extend_from_slice(b"OVERHANG_END__\n"),
        DeferredRoleFan::InternalBridge(true) => output.extend_from_slice(b"BRIDGE_START__\n"),
        DeferredRoleFan::InternalBridge(false) => output.extend_from_slice(b"BRIDGE_END__\n"),
        DeferredRoleFan::SupportInterface(true) => {
            output.extend_from_slice(b"SUPPORT_INTERFACE_START__\n");
        }
        DeferredRoleFan::SupportInterface(false) => {
            output.extend_from_slice(b"SUPPORT_INTERFACE_END__\n");
        }
        DeferredRoleFan::Ironing(true) => output.extend_from_slice(b"IRONING_START__\n"),
        DeferredRoleFan::Ironing(false) => output.extend_from_slice(b"IRONING_END__\n"),
    }
}

pub(super) struct CoolingState {
    pub(super) hybrid: super::hybrid::HybridLookups,
    variant_fans: Option<initialize::VariantFanLookup>,
    part_speed: Option<u8>,
    /// CoolingBuffer::m_current_fan_speed: requested percent before PWM clamping.
    current_part_speed: Option<u8>,
    /// The layer the equalizer is holding back.
    equalized_layer_result: Option<(usize, bool)>,
    buffered_gcode: Vec<u8>,
    rewritten_scratch: Vec<u8>,
    /// Per-filament fan ramps; indexed by the buffered tool id
    /// (`CoolingBuffer.cpp:739` `EXTRUDER_CONFIG` reads
    /// `get_at(m_current_extruder)`).
    part_fan_ramp: Vec<PartCoolingFanRamp>,
    bridge_fan: Vec<bridge_requests::Config>,
    additional_speed: Option<u8>,
    additional_fan_speed: Vec<u8>,
    auxiliary_fan: bool,
    part_cooling_fan_min_pwm: u8,
    gcode_comments: bool,
    equalizer: Option<crate::project_slice::pressure_equalizer::PressureEqualizerPass>,
    feedrate: feedrate::State,
    belt_fan_off: bool,
    equalizer_error: (u32, f64, i32, f64),
}

impl CoolingState {
    fn equalizer_slicing_error(&self, message: &'static str) -> SliceError {
        let (plate_index, layer_height, wall_loops, sparse_infill_density) = self.equalizer_error;
        SliceError::Slicing {
            message: message.to_owned(),
            plate_index,
            layer_height,
            wall_loops,
            sparse_infill_density,
            export_started: true,
        }
    }

    pub(super) fn reset_for_object_state(&mut self, reset: ResetToolState) {
        // GCode.cpp:4704–4706: every sequential object resets the cooling
        // parser position, even when the next object keeps the same tool.
        self.feedrate.reset_tool_state(reset);
        self.part_speed = None;
        self.additional_speed = None;
        self.current_part_speed = None;
        self.belt_fan_off = false;
    }

    pub(super) fn process_layer_raw(
        &mut self,
        raw: Vec<u8>,
        (layer_index, flush): (usize, bool),
        extrusion_tools: &[usize],
        output: &mut Vec<u8>,
    ) -> Result<(), SliceError> {
        self.hybrid.begin_layer();
        for &tool in extrusion_tools {
            self.hybrid.extrusion(tool);
        }
        // Upstream pipeline order (GCode.cpp:3752): generator →
        // PressureEqualizer → CoolingBuffer → fan logic. The equalizer holds
        // each layer back until the next one arrives
        // (`PressureEqualizer.cpp:174-200`), so the cooling buffer runs one
        // layer behind; `finish` drains the last layer.
        if let Some(pass) = self.equalizer.as_mut() {
            let processed = pass.process_layer(&String::from_utf8_lossy(&raw));
            let previous = match processed {
                Ok(previous) => previous,
                Err(message) => return Err(self.equalizer_slicing_error(message)),
            };
            let previous_result = self.equalized_layer_result.replace((layer_index, flush));
            self.flush_equalized_previous(output, previous, previous_result);
            return Ok(());
        }
        if self.buffered_gcode.is_empty() && flush && !self.belt_fan_off {
            let entry_tool = self.feedrate.current_tool();
            self.hybrid.fan(entry_tool);
            let (layer_time, summary) = feedrate::prepare_layer(&raw, &mut self.feedrate);
            if raw.starts_with(PART_FAN_MARKER)
                && !summary.has_mid_layer_toolchange
                && !summary.has_extra_fan_markers
            {
                let (_, replacement) =
                    self.prepare_layer_fan_replacement(layer_index, entry_tool, layer_time);
                output.reserve(raw.len() + replacement.len());
                output.extend_from_slice(&replacement);
                feedrate::append_prepared(&raw, PART_FAN_MARKER.len(), output, &mut self.feedrate);
                self.finish_cooled_layer(layer_index, layer_time);
                return Ok(());
            }
            let mut rewritten = std::mem::take(&mut self.buffered_gcode);
            rewritten.clear();
            rewritten.reserve(raw.len());
            feedrate::append_prepared(&raw, 0, &mut rewritten, &mut self.feedrate);
            self.emit_cooled_layer(
                output,
                &rewritten,
                (
                    layer_index,
                    entry_tool,
                    layer_time,
                    summary.has_mid_layer_toolchange,
                ),
            );
            rewritten.clear();
            self.buffered_gcode = rewritten;
            return Ok(());
        }
        self.buffered_gcode.extend_from_slice(&raw);
        if flush {
            self.flush_buffered_layer(output, layer_index, false);
        }
        Ok(())
    }

    pub(super) fn empty_layer(
        &mut self,
        output: &mut Vec<u8>,
        layer_index: usize,
        last_layer: bool,
    ) -> Result<(), SliceError> {
        if let Some(pass) = self.equalizer.as_mut() {
            let processed = pass.process_layer("");
            let previous = match processed {
                Ok(previous) => previous,
                Err(message) => return Err(self.equalizer_slicing_error(message)),
            };
            let previous_result = self
                .equalized_layer_result
                .replace((layer_index, last_layer));
            self.flush_equalized_previous(output, previous, previous_result);
            return Ok(());
        }
        if last_layer {
            self.flush_buffered_layer(output, layer_index, false);
        }
        Ok(())
    }

    fn flush_equalized_previous(
        &mut self,
        output: &mut Vec<u8>,
        previous: Option<String>,
        previous_result: Option<(usize, bool)>,
    ) {
        let (Some(previous), Some((previous_index, previous_flush))) = (previous, previous_result)
        else {
            return;
        };
        self.buffered_gcode.extend_from_slice(previous.as_bytes());
        if previous_flush {
            self.flush_buffered_layer(output, previous_index, true);
        }
    }

    /// The trailing NOP layer result that drains the equalizer.
    pub(super) fn finish(&mut self, output: &mut Vec<u8>) -> Result<(), SliceError> {
        let Some(pass) = self.equalizer.as_mut() else {
            return Ok(());
        };
        let flushed = pass.flush();
        let last = match flushed {
            Ok(last) => last,
            Err(message) => return Err(self.equalizer_slicing_error(message)),
        };
        let Some(last) = last else {
            return Ok(());
        };
        let (layer_index, flush) = self.equalized_layer_result.take().unwrap();
        self.buffered_gcode.extend_from_slice(last.as_bytes());
        if flush {
            self.flush_buffered_layer(output, layer_index, true);
        }
        Ok(())
    }

    /// `CoolingBuffer::process_layer` plus the fan resolution for one layer.
    /// The equalizer re-emits the `;_EXTRUDE_SET_SPEED`/`;_EXTRUDE_END`
    /// markers for the slowdown; they are stripped after the cooling.
    fn flush_buffered_layer(&mut self, output: &mut Vec<u8>, layer_index: usize, equalized: bool) {
        let mut raw = std::mem::take(&mut self.buffered_gcode);
        let entry_tool = self.feedrate.current_tool();
        self.hybrid.fan(entry_tool);
        if self.belt_fan_off {
            role_fans::mark_belt_fan_carry(&mut raw);
        }
        let mut layer = std::mem::take(&mut self.rewritten_scratch);
        layer.clear();
        layer.reserve(raw.len());
        let (layer_time, summary) = feedrate::rewrite_layer(&raw, &mut layer, &mut self.feedrate);
        raw.clear();
        self.buffered_gcode = raw;
        if equalized {
            let stripped = strip_pressure_markers(&String::from_utf8_lossy(&layer));
            layer.clear();
            layer.extend_from_slice(stripped.as_bytes());
        }
        self.emit_cooled_layer(
            output,
            &layer,
            (
                layer_index,
                entry_tool,
                layer_time,
                summary.has_mid_layer_toolchange,
            ),
        );
        layer.clear();
        self.rewritten_scratch = layer;
    }

    fn prepare_layer_fan_replacement(
        &mut self,
        layer_index: usize,
        tool: usize,
        layer_time: f32,
    ) -> (u8, Vec<u8>) {
        let fan_speed_new = self
            .ramp_for(tool, layer_index)
            .speed_for_layer_time(layer_index, Some(f64::from(layer_time)))
            .unwrap_or(0.0);
        let part_speed = fan_speed_new as u8;
        let emit_part = self
            .part_speed
            .is_none_or(|speed| f32::from(speed) != fan_speed_new)
            || self
                .current_part_speed
                .is_none_or(|speed| f32::from(speed) != fan_speed_new);
        let mut replacement = if emit_part {
            let speed = clamped_part_speed(part_speed, self.part_cooling_fan_min_pwm);
            let comment = match (self.gcode_comments, speed == 0) {
                (false, _) => "",
                (true, true) => " ; disable fan",
                (true, false) => " ; enable fan",
            };
            format!("M106 S{}{comment}\n", part_fan_pwm(speed)).into_bytes()
        } else {
            Vec::new()
        };
        if emit_part {
            self.part_speed = Some(part_speed);
            self.current_part_speed = Some(part_speed);
        }
        let additional_speed = if layer_index < self.ramp(tool).close_fan_first_layers() as usize {
            0
        } else {
            self.additional_speed_for(tool, layer_index)
        };
        if self.auxiliary_fan && self.additional_speed != Some(additional_speed) {
            self.additional_speed = Some(additional_speed);
            let comment = match (self.gcode_comments, additional_speed == 0) {
                (false, _) => "",
                (true, true) => " ; disable additional fan ",
                (true, false) => " ; enable additional fan ",
            };
            replacement.extend_from_slice(
                format!(
                    "M106 P2 S{}{comment}\n",
                    additional_fan_pwm(additional_speed)
                )
                .as_bytes(),
            );
        }
        (part_speed, replacement)
    }

    fn finish_cooled_layer(&mut self, layer_index: usize, layer_time: f32) {
        // `CoolingBuffer.cpp:840-850`: after TYPE_SET_TOOL, the retained
        // baseline follows the last buffered tool of this layer.
        self.hybrid
            .finish_cooling(self.equalized_layer_result.is_some());
        let end_tool = self.feedrate.current_tool();
        self.part_speed = Some(
            self.ramp_for(end_tool, layer_index)
                .speed_for_layer_time(layer_index, Some(f64::from(layer_time)))
                .unwrap_or(0.0) as u8,
        );
    }

    fn emit_cooled_layer(
        &mut self,
        output: &mut Vec<u8>,
        layer: &[u8],
        (layer_index, entry_tool, layer_time, has_mid_layer_toolchange): (usize, usize, f32, bool),
    ) {
        let (part_speed, replacement) =
            self.prepare_layer_fan_replacement(layer_index, entry_tool, layer_time);
        // `CoolingBuffer.cpp:834`: even empty final input updates the fan.
        if layer.is_empty() {
            output.extend_from_slice(&replacement);
        } else {
            self.stream_layer_with_fans(
                layer,
                output,
                &replacement,
                role_fans::RoleFanContext {
                    baseline: part_speed,
                    layer_index,
                    tool: entry_tool,
                    layer_time: f64::from(layer_time),
                    has_mid_layer_toolchange,
                },
            );
        }
        self.finish_cooled_layer(layer_index, layer_time);
    }

    /// The buffered tool's ramp (`EXTRUDER_CONFIG` in
    /// `CoolingBuffer.cpp:739`), falling back to slot 0 like `get_at`.
    fn ramp(&self, tool: usize) -> &PartCoolingFanRamp {
        self.part_fan_ramp
            .get(tool)
            .or_else(|| self.part_fan_ramp.first())
            .expect("fan ramps are built for at least one filament")
    }

    /// `CoolingBuffer.cpp:768-770,808`: `fan_min_speed` and `fan_max_speed`
    /// follow the filament's per-layer variant column.
    fn ramp_for(&self, tool: usize, layer_index: usize) -> PartCoolingFanRamp {
        let ramp = *self.ramp(tool);
        match &self.variant_fans {
            Some(variants) => {
                let (min, max) = variants.speeds(tool, layer_index);
                ramp.with_speeds(min, max)
            }
            None => ramp,
        }
    }

    fn additional_speed_for(&self, tool: usize, layer_index: usize) -> u8 {
        if let Some(variants) = &self.variant_fans {
            return variants.additional_speed(tool, layer_index);
        }
        self.additional_fan_speed
            .get(tool)
            .or_else(|| self.additional_fan_speed.first())
            .copied()
            .unwrap_or(0)
    }
}

fn clamped_part_speed(speed: u8, minimum: u8) -> u8 {
    if speed > 0 && speed < minimum {
        minimum
    } else {
        speed
    }
}

fn part_fan_pwm(speed: u8) -> u32 {
    (255.5 * f64::from(speed) / 100.0).floor() as u32
}

fn additional_fan_pwm(speed: u8) -> u32 {
    (255.0 * f64::from(speed) / 100.0).floor() as u32
}
