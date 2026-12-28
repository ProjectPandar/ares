//! `GCode::export_layer_filaments` (`GCode.cpp:4964-5015`): the
//! per-layer tool sets copied by `do_export` (`GCode.cpp:4725`,
//! `:4807`) sorted ascending and merged into consecutive ranges,
//! carried in the processor result's unordered_map iteration order
//! (`GCodeProcessor.hpp:410`, hash at `:201-208`).

use crate::LayerFilaments;
use crate::geometry::GccHashMap;
use crate::project_slice::gcode_emit::layers::Schedule;
use crate::project_slice::gcode_emit::tool_ordering::ToolOrdering;

fn visit(
    map: &mut GccHashMap<Vec<u32>, Vec<(u32, u32)>>,
    index: &mut u32,
    ordering: &ToolOrdering,
    sequence: &mut Vec<u32>,
) {
    for layer in &ordering.layers {
        let mut set: Vec<u32> = layer
            .extruders
            .iter()
            .map(|extruder| *extruder as u32)
            .collect();
        // GCode.cpp:5015–5029 walks each layer before sorting for the range table.
        for &filament in &set {
            if sequence.last() != Some(&filament) {
                sequence.push(filament);
            }
        }
        set.sort_unstable();
        if map.get(&set).is_none() {
            map.insert(set.clone(), Vec::new());
        }
        let ranges = map.get_mut(&set).expect("set just inserted");
        match ranges.last_mut() {
            Some(last) if last.1 + 1 == *index => last.1 = *index,
            _ => ranges.push((*index, *index)),
        }
        *index += 1;
    }
}

/// Entries in the same order the slice_info writer iterates the
/// upstream map (`bbs_3mf.cpp:8967-8989`). By-object plates
/// concatenate the scoped orderings once per printed instance
/// (`GCode.cpp:4723-4726`), skipping objects that yield no first
/// extruder; by-layer plates read the single ordering.
pub(super) fn layer_filaments(schedule: &Schedule, by_object: bool) -> (LayerFilaments, Vec<u32>) {
    let mut sequence = Vec::new();
    let mut map: GccHashMap<Vec<u32>, Vec<(u32, u32)>> = GccHashMap::default();
    let mut index = 0u32;
    if by_object {
        for (copies, ordering) in schedule.instances.iter().zip(&schedule.scoped_orderings) {
            if ordering.first_extruder.is_none() {
                continue;
            }
            for _ in copies {
                visit(&mut map, &mut index, ordering, &mut sequence);
            }
        }
    } else {
        visit(
            &mut map,
            &mut index,
            schedule.export_ordering(),
            &mut sequence,
        );
    }
    let ranges = map
        .iter()
        .map(|(set, ranges)| (set.clone(), ranges.clone()))
        .collect();
    (ranges, sequence)
}
