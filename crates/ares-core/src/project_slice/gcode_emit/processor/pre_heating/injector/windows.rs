//! `ExtruderFreeBlock` window construction (`GCodeProcessor.cpp:2431-2529`).

use std::collections::BTreeMap;
use std::iter::once;

use super::super::{ExtruderUsage, FilamentUsage, UsageBlocks, UsageEdge};

/// `ExtruderFreeBlock` (`GCodeProcessor.hpp:964-976`): the partial interval ends at `lower`.
pub(super) struct FreeBlock {
    pub(super) extruder: i32,
    pub(super) lower: u32,
    pub(super) upper: u32,
    pub(super) partial_lower: u32,
    pub(super) last_filament: i32,
    pub(super) next_filament: i32,
    pub(super) last_nozzle: i32,
    pub(super) next_nozzle: i32,
    pub(super) ignore_cooling_before_tower: bool,
}

/// `build_by_filament_blocks` (`:2431-2473`). No post-extrusion interval or tower cooling.
pub(super) fn filament_windows(blocks: &UsageBlocks<'_>) -> Vec<FreeBlock> {
    let mut per_extruder = BTreeMap::<i32, Vec<FilamentUsage>>::new();
    for block in &blocks.filaments {
        per_extruder.entry(block.extruder).or_default().push(*block);
    }
    let frame = |lower, upper| FilamentUsage {
        filament: -1,
        extruder: -1,
        nozzle: -1,
        lower,
        upper,
    };
    let start = frame(0, blocks.start_end);
    let end = frame(blocks.end_start, u32::MAX);
    let mut free_blocks = Vec::new();
    for (extruder, usages) in per_extruder {
        let framed = once(start)
            .chain(usages)
            .chain(once(end))
            .collect::<Vec<_>>();
        free_blocks.extend(framed.windows(2).map(|pair| FreeBlock {
            extruder,
            lower: pair[0].upper,
            upper: pair[1].lower,
            partial_lower: pair[0].upper,
            last_filament: pair[0].filament,
            next_filament: pair[1].filament,
            next_nozzle: pair[1].nozzle,
            last_nozzle: if pair[0].nozzle == -1 {
                pair[1].nozzle
            } else {
                pair[0].nozzle
            },
            ignore_cooling_before_tower: true,
        }));
    }
    free_blocks
}

/// `build_by_extruder_blocks` (`:2479-2529`): pair usages of the same physical extruder.
pub(super) fn extruder_windows(blocks: &UsageBlocks<'_>) -> Vec<FreeBlock> {
    let mut per_extruder = BTreeMap::<i32, Vec<&ExtruderUsage>>::new();
    for block in &blocks.extruders {
        per_extruder.entry(block.extruder).or_default().push(block);
    }
    let boundary = |line| ExtruderUsage {
        extruder: -1,
        start: UsageEdge::machine(line),
        end: UsageEdge::machine(line),
        post_extrusion_start: line,
        ignore_cooling_before_tower: false,
    };
    let start = boundary(blocks.start_end);
    let end = boundary(blocks.end_start);
    let mut free_blocks = Vec::new();
    for (extruder, usages) in per_extruder {
        let framed = once(&start)
            .chain(usages)
            .chain(once(&end))
            .collect::<Vec<_>>();
        free_blocks.extend(framed.windows(2).map(|pair| {
            let (last, next) = (pair[0], pair[1]);
            FreeBlock {
                extruder,
                lower: last.end.line,
                upper: next.start.line,
                partial_lower: last.post_extrusion_start,
                last_filament: last.end.filament,
                next_filament: next.start.filament,
                next_nozzle: next.start.nozzle,
                last_nozzle: if last.end.nozzle == -1 {
                    next.start.nozzle
                } else {
                    last.end.nozzle
                },
                ignore_cooling_before_tower: next.ignore_cooling_before_tower,
            }
        }));
    }
    free_blocks
}
