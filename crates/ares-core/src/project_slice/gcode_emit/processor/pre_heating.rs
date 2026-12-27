//! Pre-heating usage blocks and the second-pass injection of `GCodeProcessor`
//! (`GCodeProcessor.cpp:1607-1943,1960-2141`) with static nozzle mapping.
//! Physical nozzle ownership is borrowed from the retained grouping result.

mod injector;
mod parse;

use std::collections::BTreeMap;

use crate::ProjectSettings;
use crate::project_slice::gcode_emit::tool_ordering::{
    NozzleGroup, layered_group::LayeredNozzleGroupResult,
};

/// `(unsigned)-1`: a machine G-code tag that was not seen.
const SENTINEL: u32 = u32::MAX;

/// `ExtruderPreHeating::FilamentUsageBlock` (`GCodeProcessor.hpp:490-498`).
#[derive(Clone, Copy)]
struct FilamentUsage {
    filament: i32,
    extruder: i32,
    nozzle: i32,
    lower: u32,
    upper: u32,
}

/// `ExtruderUsageBlcok` (`GCodeProcessor.hpp:538-565`). The end of the
/// post-extrusion interval also ends usage of the outgoing extruder.
struct ExtruderUsage {
    extruder: i32,
    start: UsageEdge,
    end: UsageEdge,
    post_extrusion_start: u32,
    ignore_cooling_before_tower: bool,
}

struct UsageEdge {
    filament: i32,
    nozzle: i32,
    line: u32,
}

impl UsageEdge {
    fn machine(line: u32) -> Self {
        Self {
            filament: -1,
            nozzle: -1,
            line,
        }
    }
}

impl ExtruderUsage {
    fn new(extruder: i32, start: UsageEdge) -> Self {
        Self {
            extruder,
            start,
            end: UsageEdge::machine(SENTINEL),
            post_extrusion_start: SENTINEL,
            ignore_cooling_before_tower: false,
        }
    }
}

/// The usage blocks of `run_post_process`, in output line ids after `remap_gcode_id`.
struct UsageBlocks<'a> {
    filaments: Vec<FilamentUsage>,
    extruders: Vec<ExtruderUsage>,
    skippable: Vec<(u32, u32)>,
    start_end: u32,
    end_start: u32,
    layered_group: Option<&'a LayeredNozzleGroupResult>,
    published_nozzle_map: Option<&'a crate::OrcaInts>,
    current_layer_id: usize,
}

/// `TimeProcessor::InsertedLinesMap` restricted to the injector line types.
type InsertedLines = BTreeMap<u32, Vec<String>>;

/// `run_second_pass_injection`: streams `gcode` with injector lines spliced
/// after the output lines they are keyed on directly into `sink`, and shifts
/// `moves` past them (`handle_offsets_of_second_process`).
pub(super) fn inject_to_sink<'a>(
    (lines, line_map): (impl IntoIterator<Item = &'a str>, &[u32]),
    settings: &ProjectSettings,
    (nozzle_group_result, nozzle_counts, layered_group, published_nozzle_map): (
        &[NozzleGroup],
        &[i64],
        Option<&LayeredNozzleGroupResult>,
        Option<&crate::OrcaInts>,
    ),
    (gcode, moves): (&[u8], &mut crate::gcode_processor::ChunkedMoves),
    sink: &mut dyn crate::GCodeSink,
) -> Result<usize, crate::SliceError> {
    let blocks = UsageBlocks::build(
        lines,
        settings,
        nozzle_group_result,
        layered_group,
        published_nozzle_map,
    )
    .remap(line_map);
    // `:2005-2014`: the injector reads a float prefix sum of the per-move times.
    let mut elapsed = 0.0_f32;
    let times = moves
        .iter()
        .map(|vertex| {
            elapsed += vertex.time;
            elapsed
        })
        .collect::<Vec<_>>();
    let inserted = injector::Injector::new(
        settings,
        (
            nozzle_group_result,
            nozzle_counts,
            layered_group.is_some_and(LayeredNozzleGroupResult::is_dynamic),
        ),
        moves,
        &times,
        &blocks,
    )
    .run();
    let bytes_written = splice_to_sink(gcode, &inserted, sink)?;
    if !inserted.is_empty() {
        let mut keys = inserted.iter().peekable();
        let mut offset = 0;
        for vertex in moves {
            while let Some((_, added)) = keys.next_if(|(key, _)| **key < vertex.gcode_id) {
                offset += added.len() as u32;
            }
            vertex.gcode_id += offset;
        }
    }
    Ok(bytes_written)
}

/// `:2087-2108`: one cursor over the keys, advanced only when a line id equals it.
fn splice_to_sink(
    gcode: &[u8],
    inserted: &InsertedLines,
    sink: &mut dyn crate::GCodeSink,
) -> Result<usize, crate::SliceError> {
    let added = inserted.values().flatten().map(String::len).sum::<usize>();
    sink.reserve_hint(gcode.len() + added);
    let mut writer = crate::gcode_sink::ChunkWriter::new(sink);
    let mut keys = inserted.iter().peekable();
    for (index, line) in gcode.split_inclusive(|byte| *byte == b'\n').enumerate() {
        if line.starts_with(b"; EXECUTABLE_BLOCK_START") {
            writer.flush_buffer()?;
        }
        writer.push_bytes(line)?;
        if let Some((_, lines)) = keys.next_if(|(key, _)| **key as usize == index + 1) {
            for added_line in lines {
                writer.push_bytes(added_line.as_bytes())?;
            }
        }
        if line.starts_with(b"; EXECUTABLE_BLOCK_END") {
            writer.flush_buffer()?;
        }
    }
    writer.finish()
}

impl<'a> UsageBlocks<'a> {
    /// `build_usage_blocks` over every raw processor input line (`:1689-1771,1824-1835`) and
    /// the machine bounds (`:1883-1908`).
    fn build<'b>(
        lines: impl IntoIterator<Item = &'b str>,
        settings: &ProjectSettings,
        nozzle_group_result: &[NozzleGroup],
        layered_group: Option<&'a LayeredNozzleGroupResult>,
        published_nozzle_map: Option<&'a crate::OrcaInts>,
    ) -> Self {
        let mut blocks = Self {
            filaments: Vec::new(),
            // The first extruder starts without a nozzle change (`:1630-1632`).
            extruders: vec![ExtruderUsage::new(-1, UsageEdge::machine(SENTINEL))],
            skippable: Vec::new(),
            start_end: SENTINEL,
            end_start: SENTINEL,
            layered_group,
            published_nozzle_map,
            current_layer_id: 0,
        };
        for (index, line) in lines.into_iter().enumerate() {
            if line == super::super::tags::CHANGE_LAYER || line == super::super::tags::LAYER_CHANGE
            {
                blocks.current_layer_id += 1;
            }
            blocks.line(line, index as u32 + 1, settings, nozzle_group_result);
        }
        if let Some(last) = blocks.filaments.last_mut() {
            last.upper = blocks.end_start;
        }
        if blocks.extruders.len() > 1 {
            let first = blocks.filaments.first().map_or(0, |block| block.filament);
            let (nozzle, extruder) = match layered_group {
                Some(group) => {
                    let nozzle = group.first_nozzle_for_filament(first.max(0) as usize);
                    (
                        nozzle.map_or(-1, |nozzle| nozzle.group_id as i32),
                        nozzle.map_or(-1, |nozzle| nozzle.extruder as i32),
                    )
                }
                None => {
                    let nozzle = super::super::motion::tool_selection::nozzle(
                        published_nozzle_map.unwrap_or(&settings.project.gcode.filament_nozzle_map),
                        first.max(0) as usize,
                    ) as i32;
                    (nozzle, parse::extruder_of(nozzle, nozzle_group_result))
                }
            };
            let leading = &mut blocks.extruders[0];
            leading.extruder = extruder;
            leading.start = UsageEdge {
                filament: first,
                nozzle,
                line: blocks.start_end,
            };
            let trailing = blocks.extruders.last_mut().unwrap();
            trailing.post_extrusion_start = blocks.end_start;
            trailing.end = UsageEdge {
                filament: blocks.filaments.last().map_or(0, |block| block.filament),
                nozzle: blocks.filaments.last().map_or(-1, |block| block.nozzle),
                line: blocks.end_start,
            };
        }
        blocks
    }

    fn line(
        &mut self,
        line: &str,
        id: u32,
        settings: &ProjectSettings,
        nozzle_group_result: &[NozzleGroup],
    ) {
        match line.strip_prefix(';') {
            Some(" MACHINE_START_GCODE_END") => return self.start_end = id,
            Some(" MACHINE_END_GCODE_START") => return self.end_start = id,
            Some(" SKIPPABLE_START") => self.skippable.push((id, 0)),
            Some(" SKIPPABLE_END") => {
                if let Some(last) = self.skippable.last_mut() {
                    last.1 = id;
                }
            }
            _ => {}
        }
        let command = line.trim_start_matches([' ', '\t']);
        // `GCodeProcessor.cpp:1660-1686,1746-1771`: split usage around cross-head ramming.
        if let Some(rest) = command.strip_prefix("; NOZZLE_CHANGE_START ") {
            if parse::nozzle_change_edges(rest, id).is_some() {
                self.extruders.last_mut().unwrap().post_extrusion_start = id;
            }
            return;
        }
        if let Some(rest) = command.strip_prefix("; NOZZLE_CHANGE_END ") {
            if let Some((old, new)) = parse::nozzle_change_edges(rest, id) {
                self.extruders.last_mut().unwrap().end = old;
                let extruder = parse::extruder_of(new.nozzle, nozzle_group_result);
                self.extruders.push(ExtruderUsage::new(extruder, new));
            }
            return;
        }
        if let Some(rest) = command.strip_prefix("; CP_TOOLCHANGE_WIPE CT") {
            let mut fields = rest.split_ascii_whitespace();
            let contact = fields.next().and_then(|value| value.parse::<u8>().ok());
            let first_layer = fields.next().and_then(|value| value.strip_prefix("FL")) == Some("1");
            self.extruders
                .last_mut()
                .unwrap()
                .ignore_cooling_before_tower =
                contact.is_some_and(|value| value != 0 || first_layer);
            return;
        }
        let selection = if let Some(rest) = command.strip_prefix('T') {
            Some(rest)
        } else if let Some(rest) = command.strip_prefix(";VT") {
            Some(rest)
        } else if command.starts_with("M1020") {
            line.find('S').map(|position| &line[position + 1..])
        } else {
            None
        };
        if let Some(selection) = selection.and_then(parse::filament_change) {
            self.filament_change(selection, id, settings, nozzle_group_result);
        }
    }

    /// `handle_filament_change` (`:1638-1656`).
    fn filament_change(
        &mut self,
        (filament, nozzle): (i32, i32),
        id: u32,
        settings: &ProjectSettings,
        nozzle_group_result: &[NozzleGroup],
    ) {
        if self.start_end == SENTINEL || self.end_start != SENTINEL && id > self.end_start {
            return;
        }
        if let Some(last) = self.filaments.last_mut() {
            last.upper = id;
        }
        let layered = self.layered_group;
        let nozzle = if nozzle == -1 {
            match layered {
                Some(group) => group
                    .nozzle_for_filament(
                        filament.max(0) as usize,
                        i32::try_from(self.current_layer_id).unwrap_or(i32::MAX),
                    )
                    .map_or(-1, |nozzle| nozzle.group_id as i32),
                None => super::super::motion::tool_selection::nozzle(
                    self.published_nozzle_map
                        .unwrap_or(&settings.project.gcode.filament_nozzle_map),
                    filament as usize,
                ) as i32,
            }
        } else {
            nozzle
        };
        self.filaments.push(FilamentUsage {
            filament,
            extruder: parse::extruder_of(nozzle, nozzle_group_result),
            nozzle,
            lower: id,
            upper: SENTINEL,
        });
    }

    /// `remap_gcode_id` (`:1151-1160`) applied at `:1925-1943`.
    fn remap(mut self, line_map: &[u32]) -> Self {
        let remap = |id: &mut u32| {
            if let Some(output) = line_map.get(*id as usize) {
                *id = *output;
            }
        };
        for block in &mut self.filaments {
            remap(&mut block.lower);
            remap(&mut block.upper);
        }
        for block in &mut self.extruders {
            remap(&mut block.start.line);
            remap(&mut block.end.line);
            remap(&mut block.post_extrusion_start);
        }
        for (start, end) in &mut self.skippable {
            remap(start);
            remap(end);
        }
        remap(&mut self.start_end);
        remap(&mut self.end_start);
        self
    }
}
