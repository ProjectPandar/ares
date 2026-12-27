pub(super) use crate::options::parse_nozzle_counts;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::{
    ConfigValue, DynamicPrintConfig,
};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::{NozzleVolumeType, OrcaInts, ProjectSettings};

// ToolOrdering.cpp:1503-1527: the physical groups retained by the grouping result.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice::gcode_emit) struct NozzleGroup {
    pub(in crate::project_slice::gcode_emit) extruder: usize,
    pub(in crate::project_slice::gcode_emit) group_id: usize,
    pub(in crate::project_slice::gcode_emit) diameter: f64,
    pub(in crate::project_slice::gcode_emit) volume: i32,
}

impl NozzleGroup {
    pub(in crate::project_slice::gcode_emit) fn process(&self) -> crate::options::ProcessNozzle {
        crate::options::ProcessNozzle {
            physical: self.extruder,
            volume: self.volume,
        }
    }
}

// GCode.cpp:296–319: size by used assignments, then fill from the group inventory.
pub(in crate::project_slice::gcode_emit) fn nozzle_volume_types_by_nozzle_id(
    groups: Option<&[NozzleGroup]>,
    used_group_ids: impl Iterator<Item = usize>,
) -> Vec<&'static str> {
    let Some(groups) = groups else {
        return Vec::new();
    };
    let keys = NozzleVolumeType::TYPE_KEYS;
    let mut volume_types = vec![keys[0]; used_group_ids.max().unwrap_or(0) + 1];
    for group in groups {
        if let Some(name) = volume_types.get_mut(group.group_id) {
            *name = NozzleVolumeType::name_for_id(group.volume);
        }
    }
    volume_types
}

// MultiNozzleUtils.cpp:380–447: resolve the published group, not a head-local guess.
pub(super) fn process_assignments(
    nozzle_map: &OrcaInts,
    groups: &[NozzleGroup],
    count: usize,
) -> Vec<Option<crate::options::ProcessNozzle>> {
    (0..count)
        .map(|filament| {
            let id = nozzle_map.0.get(filament)?.0;
            let group = groups.iter().find(|group| group.group_id as i32 == id)?;
            Some(group.process())
        })
        .collect()
}

// MultiNozzleUtils.cpp:319-369: one physical group per head on the static path.
pub(super) fn static_groups(settings: &ProjectSettings) -> Vec<NozzleGroup> {
    settings
        .project
        .print
        .nozzle_diameter
        .0
        .iter()
        .enumerate()
        .map(|(extruder, diameter)| NozzleGroup {
            extruder,
            group_id: extruder,
            diameter: canonical_diameter(diameter.0),
            volume: settings
                .project
                .gcode
                .nozzle_volume_type
                .0
                .get(extruder)
                .copied()
                .unwrap_or(NozzleVolumeType::Standard) as i32,
        })
        .collect()
}

// utils.cpp:1784-1791: strict nearest supported diameter; first wins ties.
pub(in crate::project_slice::gcode_emit) fn canonical_diameter(diameter: f64) -> f64 {
    [0.4, 0.6, 0.8].into_iter().fold(0.2, |closest, candidate| {
        if (candidate - diameter).abs() < (closest - diameter).abs() {
            candidate
        } else {
            closest
        }
    })
}

pub(in crate::project_slice::gcode_emit) fn nozzle_count(
    traversal: &PreparedPostClassicTraversal,
) -> Vec<i64> {
    let mut config = DynamicPrintConfig::full_print_config();
    if let Some(token) = traversal
        .project
        .documents()
        .project_settings_raw
        .iter()
        .find_map(|entry| match entry {
            Ok(("extruder_max_nozzle_count", Some(token))) => Some(token),
            _ => None,
        })
    {
        config
            .set_deserialize_strict("extruder_max_nozzle_count", &token)
            .expect("validated extruder nozzle count");
    }
    let ConfigValue::Ints(counts) = config.option("extruder_max_nozzle_count") else {
        unreachable!("extruder_max_nozzle_count is an integer vector")
    };
    counts
}
