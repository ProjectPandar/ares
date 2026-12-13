use std::collections::BTreeMap;

use super::{DynamicPrintConfig, NozzleGroup, SliceError, unsupported};
use crate::NozzleVolumeType;
use crate::project_slice::gcode_emit::tool_ordering::nozzle_group::{
    canonical_diameter, parse_nozzle_counts,
};

pub(super) struct Inventory {
    by_head: [Vec<(i32, usize)>; 2],
}

impl Inventory {
    pub(super) fn resolve(
        config: &DynamicPrintConfig,
        volumes: [NozzleVolumeType; 2],
        maxima: &[usize],
        multiple_nozzles: bool,
    ) -> Result<Self, SliceError> {
        let stats_option = config.option("extruder_nozzle_stats");
        let wires = stats_option.strings();
        let mut by_head = [Vec::new(), Vec::new()];
        for (head, (groups, volume)) in by_head.iter_mut().zip(volumes).enumerate() {
            let hybrid = volume == NozzleVolumeType::Hybrid;
            let volume = volume as i32;
            let maximum = maxima.get(head).copied().unwrap_or(1);
            let stats = wires
                .get(head)
                .map_or_else(BTreeMap::new, |wire| parse_nozzle_counts(wire));
            if !multiple_nozzles
                && !stats.is_empty()
                && (stats.len() != 1 || stats.get(&volume) != Some(&1) || hybrid)
            {
                return Err(unsupported());
            }
            // ToolOrdering.cpp:1506–1526: each populated Hybrid head uses
            // all keyed volumes. Concrete heads use their own entry; absent
            // or empty inventory falls back to the configured maximum.
            if hybrid && !stats.is_empty() {
                groups.extend(
                    stats
                        .into_iter()
                        .map(|(volume, count)| (volume, count.max(0) as usize)),
                );
                continue;
            }
            let count = if multiple_nozzles && !stats.is_empty() {
                stats.get(&volume).copied().unwrap_or_default().max(0) as usize
            } else {
                maximum
            };
            groups.push((volume, count));
        }
        Ok(Self { by_head })
    }

    pub(super) fn has_empty_head(&self) -> bool {
        self.by_head
            .iter()
            .any(|groups| groups.iter().all(|&(_, count)| count == 0))
    }

    // MultiNozzleUtils.cpp:25–40: order by head, diameter (one per head),
    // and volume; assign a dense ID only to each physical nozzle.
    pub(super) fn expand(&self, diameters: &crate::OrcaFloats) -> Vec<NozzleGroup> {
        let mut groups = Vec::new();
        for (extruder, (diameter, entries)) in diameters.0.iter().zip(&self.by_head).enumerate() {
            let diameter = canonical_diameter(diameter.0);
            let volumes = entries
                .iter()
                .flat_map(|&(volume, count)| std::iter::repeat_n(volume, count));
            for volume in volumes {
                groups.push(NozzleGroup {
                    extruder,
                    group_id: groups.len(),
                    diameter,
                    volume,
                });
            }
        }
        groups
    }
}
