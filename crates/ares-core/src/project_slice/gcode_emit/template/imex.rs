use std::collections::BTreeMap;

use crate::{
    OrcaInt,
    arrangement::imex_zones::{
        IMEX_PRIMARY_MODE, parse_imex_active_tools, parse_imex_head_filament_map,
    },
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::super::value::{Config, Value};

#[derive(Clone, Default)]
pub(in crate::project_slice::gcode_emit) struct Mode {
    name: String,
    index: usize,
    pub(super) script: String,
    head_filament_map: String,
    active_heads: Vec<i32>,
    head_slots: BTreeMap<i32, usize>,
}

impl Mode {
    pub(super) fn resolve(traversal: &PreparedPostClassicTraversal) -> Self {
        let settings = &traversal.resolved.views.full;
        let printer = &settings.printer.gcode;
        let head_filament_map = settings.process.object.imex_head_filament_map.0.clone();
        if !printer.is_imex.0 || traversal.objects.is_empty() {
            return Self {
                head_filament_map,
                ..Self::default()
            };
        }
        let (first, _) = traversal.print_object_config(0);
        let head_filament_map = first.object.imex_head_filament_map.0.clone();
        let mut name = first.object.imex_parallel_mode.0.as_str();
        if name.is_empty() {
            name = IMEX_PRIMARY_MODE;
        }
        // IMEXHelpers.cpp:648-678: exact name lookup with independent sibling arrays.
        let find = |name| printer.imex_mode_names.0.iter().position(|row| row == name);
        let mut row = find(name);
        let mut active_heads = Vec::new();
        let mut head_slots = BTreeMap::new();
        if name != IMEX_PRIMARY_MODE {
            let roster = row.and_then(|index| printer.imex_mode_active_tools.0.get(index));
            if let Some(roster) = roster.filter(|roster| !roster.is_empty()) {
                active_heads = parse_imex_active_tools(roster)
                    .into_iter()
                    .map(|(head, _)| head)
                    .collect();
                head_slots = parse_imex_head_filament_map(&head_filament_map);
            } else {
                // GCode.cpp:4141-4219 falls back to Primary for missing rosters.
                name = IMEX_PRIMARY_MODE;
                row = find(name);
            }
        }
        Self {
            name: name.to_owned(),
            head_filament_map,
            active_heads,
            head_slots,
            index: row.unwrap_or_default(),
            script: row
                .and_then(|index| printer.imex_mode_gcodes.0.get(index))
                .cloned()
                .unwrap_or_default(),
        }
    }

    pub(in crate::project_slice::gcode_emit) fn is_parallel(&self) -> bool {
        !self.name.is_empty() && self.name != IMEX_PRIMARY_MODE
    }

    pub(in crate::project_slice::gcode_emit) fn active_heads(&self) -> &[i32] {
        &self.active_heads
    }

    pub(in crate::project_slice::gcode_emit) fn physical_head(
        &self,
        physical_map: &[OrcaInt],
        slot: usize,
    ) -> Option<i32> {
        if !self.is_parallel() {
            return None;
        }
        physical_map
            .get(slot)
            .map(|head| head.0)
            .filter(|&head| head >= 0)
    }

    // IMEXHelpers.cpp:556–575 resolves the override in physical-map slot space.
    pub(in crate::project_slice::gcode_emit) fn filament_for_head(
        &self,
        physical_map: &[OrcaInt],
        head: i32,
    ) -> Option<usize> {
        self.head_slots
            .get(&head)
            .copied()
            .filter(|&slot| slot < physical_map.len())
            .or_else(|| physical_map.iter().position(|route| route.0 == head))
    }

    pub(super) fn insert(&self, config: &mut Config) {
        config.insert("imex_mode", Value::String(self.name.clone()));
        config.insert("imex_mode_index", Value::Integer(self.index as i64));
        config.insert("imex_mode_gcode", Value::String(self.script.clone()));
        config.insert(
            "imex_head_filament_map",
            Value::String(self.head_filament_map.clone()),
        );
    }
}
