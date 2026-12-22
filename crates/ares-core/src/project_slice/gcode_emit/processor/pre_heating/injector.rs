//! `GCodeProcessor::PreCoolingInjector` (`GCodeProcessor.cpp:2150-2529`).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::parse::extruder_of;
use super::{InsertedLines, UsageBlocks};
use crate::project_slice::gcode_emit::tool_ordering::NozzleGroup;
use crate::{Nullable, NullableFloats, OrcaInts, ProjectSettings};

mod windows;

use windows::{FreeBlock, extruder_windows, filament_windows};

/// `room_temperature` (`:2374`).
const ROOM_TEMPERATURE: f32 = 25.0;

/// One `add_M104_lines` call (`:2333-2370`).
struct Command<'a> {
    extruder: i32,
    temperature: i32,
    /// The next filament of an `M632 S<filament> W` … `M633` group around a heating line.
    skippable: Option<i32>,
    next_nozzle: i32,
    comment: &'a str,
}

pub(super) struct Injector<'a> {
    settings: &'a ProjectSettings,
    nozzle_group_result: &'a [NozzleGroup],
    nozzle_counts: &'a [i64],
    dynamic_nozzle_map: bool,
    moves: &'a crate::gcode_processor::ChunkedMoves,
    times: &'a [f32],
    skippable: &'a [(u32, u32)],
    free_blocks: Vec<FreeBlock>,
    inserted: InsertedLines,
}

impl<'a> Injector<'a> {
    /// `build_extruder_free_blocks` (`:2197-2206`).
    pub(super) fn new(
        settings: &'a ProjectSettings,
        (nozzle_group_result, nozzle_counts, dynamic_nozzle_map): (
            &'a [NozzleGroup],
            &'a [i64],
            bool,
        ),
        moves: &'a crate::gcode_processor::ChunkedMoves,
        times: &'a [f32],
        blocks: &'a UsageBlocks<'_>,
    ) -> Self {
        let mut free_blocks = if blocks.extruders.len() > 1 {
            extruder_windows(blocks)
        } else {
            filament_windows(blocks)
        };
        free_blocks.sort_by_key(|block| (block.lower, block.upper));
        Self {
            settings,
            nozzle_group_result,
            nozzle_counts,
            dynamic_nozzle_map,
            moves,
            times,
            skippable: &blocks.skippable,
            free_blocks,
            inserted: InsertedLines::new(),
        }
    }

    /// `process_pre_cooling_and_heating` (`:2150-2193`): per extruder, every free block cools
    /// and all but the last also heat.
    pub(super) fn run(mut self) -> InsertedLines {
        let mut per_extruder = BTreeMap::<i32, Vec<FreeBlock>>::new();
        for block in std::mem::take(&mut self.free_blocks) {
            per_extruder.entry(block.extruder).or_default().push(block);
        }
        for blocks in per_extruder.into_values() {
            let count = blocks.len();
            for (index, block) in blocks.iter().enumerate() {
                let current = self.temperature(block.last_filament, 140, false);
                let target =
                    self.temperature(block.next_filament, 0, !block.ignore_cooling_before_tower);
                self.inject(block, (current, target), index + 1 != count);
            }
        }
        self.inserted
    }

    /// `get_nozzle_temp` (`:2156-2164`); the injector uses non-first-layer temperatures.
    fn temperature(&self, filament: i32, missing: i32, apply_delta: bool) -> f32 {
        if filament == -1 {
            return missing as f32;
        }
        let index = filament as usize;
        let delta = if apply_delta
            && let Some(Nullable::Value(value)) = self
                .settings
                .filament
                .gcode
                .filament_preheat_temperature_delta
                .get(index)
        {
            value.0
        } else {
            0.0
        };
        (f64::from(self.nozzle_temperature(index)) - delta) as i32 as f32
    }

    /// `m_filament_nozzle_temp` (`:3189-3192`): the first-layer temperature replaces 0.
    fn nozzle_temperature(&self, filament: usize) -> i32 {
        let print = &self.settings.filament.print;
        match get_at(&print.nozzle_temperature, filament) {
            0 => get_at(&print.nozzle_temperature_initial_layer, filament),
            temperature => temperature,
        }
    }

    /// `is_pre_cooling_valid` and `get_partial_free_cooling_thres` (`:2224-2236`): the
    /// temperature drop of a valid post-extrusion cooling.
    fn post_extrusion_drop(&self, filament: i32) -> Option<f32> {
        let filaments = self.settings.filament.gcode.filament_diameter.0.len();
        let index = usize::try_from(filament)
            .ok()
            .filter(|index| *index < filaments)?;
        let nozzle = self.nozzle_temperature(index);
        let pre_cooling = &self
            .settings
            .filament
            .gcode
            .filament_pre_cooling_temperature;
        match pre_cooling.get(index)? {
            Nullable::Value(value) if value.0 > 0 && value.0 < nozzle => {
                Some(nozzle as f32 - value.0 as f32)
            }
            _ => None,
        }
    }

    /// `inject_cooling_heating_command` (`:2217-2424`) with pre-cooling always on, so its
    /// heating-only branch is never taken.
    fn inject(&mut self, block: &FreeBlock, (mut current, target): (f32, f32), heating: bool) {
        let lower = self.position(block.lower);
        let upper = self.position(block.upper);
        let partial_lower = self.position(block.partial_lower);
        // Both intervals end just before the move at their upper line ID (`:2297-2329`).
        if lower == self.moves.len()
            || upper == 0
            || lower == 0
            || partial_lower == self.moves.len()
        {
            return;
        }
        let upper = upper - 1;
        let gap = self.times[upper] - self.times[lower - 1];
        let partial_gap = self.times[lower - 1]
            - partial_lower
                .checked_sub(1)
                .map_or(0.0, |index| self.times[index]);
        let post_drop = self.post_extrusion_drop(block.last_filament);
        let threshold_gap = if post_drop.is_some() {
            gap + partial_gap
        } else {
            gap
        };
        if lower >= upper || threshold_gap < 0.0 {
            return;
        }
        let extruder = extruder_of(block.last_nozzle, self.nozzle_group_result);
        let gcode = &self.settings.printer.gcode;
        let heating_rate = rate(&gcode.hotend_heating_rate, extruder);
        let cooling_rate = rate(&gcode.hotend_cooling_rate, extruder);
        let command = |temperature, skippable, comment| Command {
            extruder,
            temperature,
            skippable,
            next_nozzle: block.next_nozzle,
            comment,
        };
        if let Some(drop) = post_drop {
            let cooling = current.min(drop.min(partial_gap * cooling_rate));
            current = ROOM_TEMPERATURE.max(current - cooling);
            let comment = "Multi extruder pre cooling in post extrusion";
            self.add(block.partial_lower, command(current as i32, None, comment));
        }
        if !heating {
            if target < current {
                let temperature = (ROOM_TEMPERATURE as i32).max(target as i32);
                self.add(
                    block.lower,
                    command(temperature, None, "Multi extruder pre cooling"),
                );
            }
            return;
        }
        let middle = ROOM_TEMPERATURE.max(
            (current * heating_rate + target * cooling_rate - gap * cooling_rate * heating_rate)
                / (cooling_rate + heating_rate),
        );
        let start = self.times[upper] - (target - middle) / heating_rate;
        // `std::upper_bound` with `start < time`.
        let after = lower
            + self.times[lower..=upper]
                .partition_point(|time| start.partial_cmp(time) != Some(Ordering::Less));
        if after == lower {
            return;
        }
        let heat = self.before_skippable(after - 1, lower);
        let cooling_time = self.times[heat] - self.times[lower];
        let drop = ((cooling_time * cooling_rate) as i32).min(current as i32);
        if drop == 0 {
            return;
        }
        let temperature = (ROOM_TEMPERATURE as i32).max(current as i32 - drop);
        self.add(
            block.lower,
            command(temperature, None, "Multi extruder pre cooling"),
        );
        let heating = command(
            target as i32,
            Some(block.next_filament),
            "Multi extruder pre heating",
        );
        self.add(self.moves[heat].gcode_id, heating);
    }

    /// `std::lower_bound` of the moves by `gcode_id`.
    fn position(&self, gcode_id: u32) -> usize {
        self.moves
            .partition_point(|vertex| vertex.gcode_id < gcode_id)
    }

    /// `adjust_iter` backwards (`:2265-2290`): moves the heating move before the SKIPPABLE
    /// range it sits in, without leaving `[lower, heat]`.
    fn before_skippable(&self, mut heat: usize, lower: usize) -> usize {
        while heat != lower {
            let id = self.moves[heat].gcode_id;
            let next = self.skippable.partition_point(|range| range.0 <= id);
            let Some(&(start, end)) = next.checked_sub(1).map(|index| &self.skippable[index])
            else {
                break;
            };
            if id > end || start == 0 {
                break;
            }
            let first = lower
                + self
                    .moves
                    .partition_range(lower..heat, |vertex| vertex.gcode_id < start);
            if first == lower {
                break;
            }
            heat = first - 1;
        }
        heat
    }

    /// `add_M104_lines` / `format_line_M104` (`:2333-2370`).
    fn add(&mut self, key: u32, command: Command<'_>) {
        let map = &self.settings.printer.gcode.physical_extruder_map.0;
        let physical = map
            .get(command.extruder as usize)
            .map_or(command.extruder, |id| id.0);
        let lines = self.inserted.entry(key).or_default();
        if let Some(filament) = command.skippable {
            let count = self
                .nozzle_counts
                .get(command.extruder as usize)
                .or_else(|| self.nozzle_counts.first())
                .copied()
                .unwrap_or(1);
            let mut line = format!("M632 S{filament}");
            if self.dynamic_nozzle_map {
                line.push_str(&format!(" H{}", command.next_nozzle));
            }
            if count > 1 {
                line.push_str(" N R");
            }
            line.push_str(" W\n");
            lines.push(line);
        }
        lines.push("M400\n".to_owned());
        lines.push(format!(
            "M104 T{physical} S{} N0 ;{}\n",
            command.temperature, command.comment
        ));
        if command.skippable.is_some() {
            lines.push("M633\n".to_owned());
        }
    }
}

/// `ConfigOptionVector::get_at`.
fn get_at(values: &OrcaInts, index: usize) -> i32 {
    values.0.get(index).unwrap_or(&values.0[0]).0
}

/// `value_at_or_front(rates, extruder, 1.0)` narrowed to `float`; nil is NaN.
fn rate(rates: &NullableFloats, extruder: i32) -> f32 {
    let Some(first) = rates.0.first() else {
        return 1.0;
    };
    match rates.0.get(extruder as usize).unwrap_or(first) {
        Nullable::Value(value) => value.0 as f32,
        Nullable::Nil => f32::NAN,
    }
}
