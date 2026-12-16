use std::collections::BTreeMap;

use super::{DynamicPrintConfig, NozzleGroup};
use crate::NozzleVolumeType;
use crate::project_slice::gcode_emit::tool_ordering::nozzle_group::{
    canonical_diameter, parse_nozzle_counts,
};

pub(super) struct Inventory {
    by_head: Vec<Vec<(i32, usize)>>,
}

impl Inventory {
    pub(super) fn resolve(
        config: &DynamicPrintConfig,
        volumes: [NozzleVolumeType; 2],
        maxima: &[usize],
        heads: usize,
    ) -> Self {
        let stats_option = config.option("extruder_nozzle_stats");
        let wires = stats_option.strings();
        let mut by_head = Vec::with_capacity(heads);
        for (head, volume) in volumes.into_iter().take(heads).enumerate() {
            let mut groups = Vec::new();
            let hybrid = volume == NozzleVolumeType::Hybrid;
            let volume = volume as i32;
            let maximum = maxima.get(head).copied().unwrap_or(1);
            let stats = wires
                .get(head)
                .map_or_else(BTreeMap::new, |wire| parse_nozzle_counts(wire));
            // ToolOrdering.cpp:1506–1526: each populated Hybrid head uses
            // all keyed volumes. Concrete heads use their own entry; absent
            // or empty inventory falls back to the configured maximum.
            if hybrid && !stats.is_empty() {
                groups.extend(
                    stats
                        .into_iter()
                        .map(|(volume, count)| (volume, count.max(0) as usize)),
                );
                by_head.push(groups);
                continue;
            }
            let count = if !stats.is_empty() {
                stats.get(&volume).copied().unwrap_or_default().max(0) as usize
            } else {
                maximum
            };
            groups.push((volume, count));
            by_head.push(groups);
        }
        Self { by_head }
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
