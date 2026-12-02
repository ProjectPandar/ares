use super::{DynamicPrintConfig, NozzleGroup, SliceError, unsupported};
use crate::project_slice::gcode_emit::tool_ordering::nozzle_group::{
    canonical_diameter, parse_nozzle_counts,
};

pub(super) fn apply_nozzle_stats(
    config: &DynamicPrintConfig,
    volumes: &[i32; 2],
    counts: &mut [usize],
) {
    for (head, (count, wire)) in counts
        .iter_mut()
        .zip(config.option("extruder_nozzle_stats").strings())
        .enumerate()
    {
        let stats = parse_nozzle_counts(wire);
        if !stats.is_empty() {
            *count = stats
                .get(&volumes[head])
                .copied()
                .unwrap_or_default()
                .max(0) as usize;
        }
    }
}

// ToolOrdering.cpp:1503-1527: expand each extruder into physical nozzle groups.
pub(super) fn build_nozzle_groups(
    counts: &[usize],
    volumes: &[i32; 2],
    diameters: &crate::OrcaFloats,
) -> Vec<NozzleGroup> {
    let mut groups = Vec::new();
    let mut group_id = 0;
    for (extruder, diameter) in diameters.0.iter().enumerate() {
        let count = counts.get(extruder).copied().unwrap_or(1);
        let diameter = canonical_diameter(diameter.0);
        for _ in 0..count {
            groups.push(NozzleGroup {
                extruder,
                group_id,
                diameter,
                volume: volumes[extruder],
            });
            group_id += 1;
        }
    }
    groups
}

// FilamentGroup.cpp:215–243,955–976: bound the raw search before estimating deduplication.
pub(super) fn fits_small_enumeration(counts: [usize; 2], volumes: [i32; 2], used: usize) -> bool {
    let [first, second] = counts;
    let nozzles = first + second;
    let raw = nozzles.saturating_pow(used as u32);
    if raw > 10_000_000 {
        return false;
    }
    if nozzles <= 1 || used == 0 {
        return true;
    }
    // Nozzle zero is its own class. With empty inventory, the other nozzles
    // share a class whenever their volume types match, even across heads.
    let equivalent = if volumes[0] == volumes[1] {
        [nozzles - 1, 0]
    } else if first == 0 {
        [0, second - 1]
    } else {
        [first - 1, second]
    };
    // The source's signed factorial product must be representable.
    equivalent
        .into_iter()
        .flat_map(|count| 2..=count)
        .try_fold(1_i32, |divisor, factor| divisor.checked_mul(factor as i32))
        .is_some_and(|divisor| raw / (divisor as usize) < 10_000)
}

pub(super) fn check_nozzle_stats(
    config: &DynamicPrintConfig,
    volumes: &[i32; 2],
) -> Result<(), SliceError> {
    // PrintConfig.cpp:940–972 / ToolOrdering.cpp:1508–1530. One physical
    // nozzle of one volume type is the admitted inventory boundary.
    for (head, wire) in config
        .option("extruder_nozzle_stats")
        .strings()
        .iter()
        .enumerate()
        .take(2)
    {
        let stats = parse_nozzle_counts(wire);
        if !stats.is_empty() {
            if stats.len() != 1 || stats.values().any(|v| *v != 1) || stats.contains_key(&2) {
                return Err(unsupported());
            }
            // Non-hybrid build_nozzle_groups retains the configured volume.
            if !stats.contains_key(&volumes[head]) {
                return Err(unsupported());
            }
        }
    }
    Ok(())
}
