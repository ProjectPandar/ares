//! `ToolOrdering.cpp` materialized layer tools and writer-used IDs.

mod belt_purge;
mod collect;
mod custom_gcodes;
mod filament_change_stats;
mod finish;
mod first_layer;
use finish::{apply_reorder, finalize_ordering, finish_layers};
mod initialize;
use initialize::{initialize_layers, initialize_layers_scoped, layer_index};
pub(in crate::project_slice::gcode_emit) mod layered_group;
pub(super) mod mixed;
mod partitions;
mod prescan;
mod print_sequence;
mod recommend;
pub(in crate::project_slice::gcode_emit) use prescan::slice_filament_sets;

fn group_result_from_maps(
    nozzle_groups: &[NozzleGroup],
    maps: impl Iterator<Item = i32>,
    used: &[usize],
) -> Option<layered_group::LayeredNozzleGroupResult> {
    let map: Vec<i32> = maps
        .map(|group_id| {
            nozzle_groups
                .iter()
                .position(|group| group.group_id as i32 == group_id)
                .map_or(-1, |index| index as i32)
        })
        .collect();
    layered_group::LayeredNozzleGroupResult::single(map, nozzle_groups, used)
}

fn current_group_result(
    ordering: &ToolOrdering,
    traversal: &PreparedPostClassicTraversal,
) -> Option<layered_group::LayeredNozzleGroupResult> {
    if let Some(group) = &ordering.layered_group {
        return Some(group.clone());
    }
    let settings = &traversal.resolved.views.full;
    let total = settings.filament.gcode.filament_colour.0.len();
    let used = ordering.grouped_filaments.clone();
    if let Some(published) = &traversal.resolved.published_maps {
        return group_result_from_maps(
            &ordering.nozzle_groups,
            published.nozzles.0.iter().take(total).map(|value| value.0),
            &used,
        );
    }
    group_result_from_maps(
        &ordering.nozzle_groups,
        (0..total).map(|id| {
            settings
                .project
                .gcode
                .filament_map
                .0
                .get(id)
                .map_or(0, |value| value.0 - 1)
        }),
        &used,
    )
}

pub(super) fn layer_sequences(layers: &[LayerTools]) -> Vec<Vec<usize>> {
    layers.iter().map(|layer| layer.extruders.clone()).collect()
}

pub(super) fn layers_from_sequences(sequences: &[Vec<usize>]) -> Vec<LayerTools> {
    sequences
        .iter()
        .map(|extruders| LayerTools {
            extruders: extruders.clone(),
            ..Default::default()
        })
        .collect()
}

pub(super) fn compute_filament_change_stats(
    ordering: &mut ToolOrdering,
    traversal: &PreparedPostClassicTraversal,
    current_sequences: Vec<Vec<usize>>,
    root_sequences: Vec<Vec<usize>>,
    best: Option<(layered_group::LayeredNozzleGroupResult, Vec<Vec<usize>>)>,
) -> Result<(), crate::SliceError> {
    use filament_change_stats::{FilamentChangeStatsSet, calc, flush_matrices};
    let settings = &traversal.resolved.views.full;
    let heads = settings.project.print.nozzle_diameter.0.len();
    let total = settings.filament.gcode.filament_colour.0.len();
    let used = {
        let mut used = ordering
            .layers
            .iter()
            .flat_map(|layer| layer.extruders.iter().copied())
            .collect::<Vec<_>>();
        used.sort_unstable();
        used.dedup();
        used
    };
    let matrices = flush_matrices(settings);
    let current_group = current_group_result(ordering, traversal);
    let curr = current_group
        .as_ref()
        .map(|group| calc(settings, group, &matrices, &current_sequences))
        .unwrap_or_default();
    let mut stats = FilamentChangeStatsSet::default();
    if heads <= 1 {
        stats.single = curr;
    } else {
        stats.curr = curr;
        if settings.project.gcode.filament_map_mode == crate::ProjectFilamentMapMode::AutoForFlush {
            stats.best = curr;
        } else if let Some((group, sequences)) = best {
            stats.best = calc(settings, &group, &matrices, &sequences);
        }
        let single_maps = vec![0usize; total];
        let root_layers = layers_from_sequences(&root_sequences);
        let single_sequences =
            reorder::sequences_for_maps(&root_layers, traversal, false, Some(&single_maps))?;
        let single_group = NozzleGroup {
            extruder: 0,
            group_id: 0,
            diameter: 0.0,
            volume: 0,
        };
        if let Some(group) =
            layered_group::LayeredNozzleGroupResult::single(vec![0; total], &[single_group], &used)
        {
            stats.single = calc(settings, &group, &matrices, &single_sequences);
        }
    }
    ordering.filament_change_stats = stats;
    Ok(())
}

pub(super) use recommend::build_recommended;
pub(in crate::project_slice::gcode_emit) use recommend::filament_group::dynamic::NozzleStatusRecorder;
pub(in crate::project_slice::gcode_emit) use recommend::process_sequential_grouping;
mod reorder;
mod sequential;
mod statistics;
mod tower_support;

pub(in crate::project_slice::gcode_emit) use sequential::listing;
pub(super) use sequential::{
    CopyOrdering, CopyPlan, ExportOrdering, build as build_sequential, build_copy_orderings,
    build_process_orderings, build_startup_orderings,
};

mod nozzle_group;
pub(super) use nozzle_group::{NozzleGroup, nozzle_count, nozzle_volume_types_by_nozzle_id};
pub(super) mod wiping;

use collect::CollectedLayers;
pub(super) use collect::{object_options, print_extruders};
pub(super) use partitions::max_layer_height;

mod export_scope;
pub(in crate::project_slice::gcode_emit) use export_scope::export_started;

use crate::project_slice::{
    belt::brim::BeltBrimPlan, island_print_order::OrderedExtrusionLayer,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
    support_material::InstalledSupportLayer,
};

#[derive(Default)]
pub(super) struct LayerTools {
    pub(super) print_z: f64,
    pub(super) extruders: Vec<usize>,
    /// `LayerTools::extruder_override` (`ToolOrdering.cpp:837`), zero-based for export.
    pub(super) extruder_override: Option<usize>,
    pub(super) mixed_resolution: Vec<(usize, usize)>,
    pub(super) mixed_sublayers: Vec<mixed::MixedSublayerGroup>,
    has_object: bool,
    has_support: bool,
    pub(super) wipe_tower_partitions: usize,
    pub(super) has_wipe_tower: bool,
    pub(super) wipe_tower_layer_height: f64,
    /// `ToolOrdering.hpp:187-194` (v2.5.5 135f383e): print_z of the tower
    /// layer this layer's tool changes print on; a layer too thin to be its
    /// own tower layer joins the one below.
    pub(super) wipe_tower_print_z: f64,
    /// Whether this layer finishes its wipe tower layer.
    pub(super) wipe_tower_layer_ends: bool,
    pub(super) wiping: wiping::WipingExtrusions,
    /// `LayerTools::custom_gcode` (`ToolOrdering.hpp:168`).
    pub(super) custom_gcode: Option<crate::gcode_processor::CustomGCodeItem>,
}

impl LayerTools {
    pub(super) fn joins_wipe_tower_layer_below(&self) -> bool {
        self.has_wipe_tower && self.wipe_tower_print_z != self.print_z
    }

    /// `ToolOrdering.cpp:122-178`: zero-based slot from a 1-based region value, override first.
    pub(super) fn slot_tool(&self, filament: i32) -> usize {
        self.extruder_override.unwrap_or_else(|| {
            if filament <= 0 {
                0
            } else {
                (filament - 1) as usize
            }
        })
    }

    /// `ToolOrdering.hpp:195-200`: map a virtual mixed slot to its physical component.
    pub(super) fn resolve_mixed(&self, slot: usize) -> usize {
        self.mixed_resolution
            .iter()
            .find_map(|&(virtual_id, physical)| (virtual_id == slot).then_some(physical))
            .unwrap_or(slot)
    }

    /// `LayerTools::extruder`: override first, then the mixed component.
    pub(super) fn extruder(&self, filament: i32) -> usize {
        self.resolve_mixed(self.slot_tool(filament))
    }
}

pub(super) struct ToolOrdering {
    pub(super) layers: Vec<LayerTools>,
    pub(super) nozzle_groups: Vec<NozzleGroup>,
    pub(super) grouped_filaments: Vec<usize>,
    pub(super) used_mixed_filaments: Vec<usize>,
    all_extruders: Vec<usize>,
    last_layer_per_extruder: Vec<Option<f64>>,
    pub(super) first_extruder: Option<usize>,
    pub(super) tower_type: Option<crate::WipeTowerType>,
    pub(super) layered_group: Option<layered_group::LayeredNozzleGroupResult>,
    pub(super) saved_diagnostics: Vec<crate::SavedProjectDiagnostic>,
    pub(super) filament_change_stats: filament_change_stats::FilamentChangeStatsSet,
}

impl ToolOrdering {
    /// `ToolOrdering::last_extruder` (`ToolOrdering.cpp:932-935`): the
    /// trailing extruder of the last non-empty layer.
    pub(super) fn last_extruder(&self) -> Option<usize> {
        self.layers
            .iter()
            .rev()
            .find(|layer| !layer.extruders.is_empty())
            .and_then(|layer| layer.extruders.last().copied())
    }

    pub(super) fn initial_extruder(&self, settings: &crate::ProjectSettings) -> usize {
        if settings.process.print.print_sequence == crate::ProcessPrintSequence::ByObject {
            self.ordered_tools().next().unwrap_or(0)
        } else if self.tower_type == Some(crate::WipeTowerType::Type2)
            && !settings
                .process
                .gcode
                .single_extruder_multi_material_priming
                .0
        {
            *self
                .all_extruders
                .last()
                .expect("active tower has a printing tool")
        } else {
            self.first_extruder.unwrap_or(0)
        }
    }
    /// `DoExport::total_toolchanges_from_ordering` (`GCode.cpp:2289–2300`).
    /// `ToolOrdering::cal_most_used_extruder` (`ToolOrdering.cpp:955-981`):
    /// per physical extruder (`filament_map[f] - 1`), count the layers it
    /// appears on (distinct per layer); the highest index wins ties.
    pub(super) fn most_used_extruder(
        &self,
        traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
    ) -> usize {
        let views = &traversal.resolved.views.full;
        statistics::most_used_extruder(
            &self.layers,
            &views.project.gcode.filament_map.0,
            views.project.print.nozzle_diameter.0.len(),
        )
    }

    pub(super) fn total_toolchanges(&self) -> usize {
        let mut last = None;
        let mut changes = 0;
        for filament in self.ordered_tools() {
            if last.is_some_and(|last| last != filament) {
                changes += 1;
            }
            last = Some(filament);
        }
        changes
    }

    pub(super) fn all_extruders(&self) -> &[usize] {
        &self.all_extruders
    }

    /// `ToolOrdering::cal_max_additional_fan` (`ToolOrdering.cpp:1314-1333`):
    /// maximum fan value over used layer-tool filaments, using
    /// `filament_self_index` columns when the config holds one value per
    /// extruder variant.
    pub(super) fn cal_max_additional_fan(&self, settings: &crate::ProjectSettings) -> f64 {
        let mut used = self
            .layers
            .iter()
            .flat_map(|layer| layer.extruders.iter().copied())
            .collect::<Vec<_>>();
        used.sort_unstable();
        used.dedup();
        let Some(&last) = used.last() else {
            return 0.0;
        };
        let fans = &settings.filament.print.additional_cooling_fan_speed.0;
        let self_index = &settings.project.preset.filament_self_index.0;
        let columns = fans.len().max(last + 1);
        let mut max_fan = 0.0_f64;
        for column in 0..columns {
            let filament = if self_index.len() == columns {
                self_index[column].0.wrapping_sub(1)
            } else {
                column as i32
            };
            if filament < 0 || !used.contains(&(filament as usize)) {
                continue;
            }
            let value = fans
                .get(column)
                .or_else(|| fans.first())
                .map_or(0, |value| value.0);
            max_fan = max_fan.max(f64::from(value));
        }
        max_fan
    }

    pub(super) fn is_last_extrusion_layer(&self, print_z: f64, extruder_id: usize) -> bool {
        self.last_layer_per_extruder
            .get(extruder_id)
            .and_then(|last| *last)
            .is_none_or(|last| print_z >= last - 1e-4)
    }

    pub(super) fn ordered_tools(&self) -> impl Iterator<Item = usize> + '_ {
        self.layers
            .iter()
            .flat_map(|layer| layer.extruders.iter().copied())
    }

    pub(super) fn for_layer(&self, print_z: f64) -> &LayerTools {
        &self.layers[layer_index(&self.layers, print_z)]
    }

    pub(super) fn tools_for_layer(&self, print_z: f64) -> &[usize] {
        let index = layer_index(&self.layers, print_z);
        &self.layers[index].extruders
    }
}

/// Which objects an ordering pass covers: the by-layer pass over every
/// object, or the sequential per-object pass
/// (`ToolOrdering(object, final_extruder_id)`, `ToolOrdering.cpp:396-436`)
/// seeded with the previous object's final extruder through the dontcare
/// handling (`ToolOrdering.cpp:253-300`).
pub(super) enum OrderingScope {
    All,
    Object {
        object: usize,
        seed_extruder: Option<usize>,
    },
    ObjectPrescan {
        object: usize,
        seed_extruder: Option<usize>,
    },
}

pub(super) fn build(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    scope: OrderingScope,
) -> Result<ToolOrdering, crate::SliceError> {
    let seeded = match scope {
        OrderingScope::Object { seed_extruder, .. }
        | OrderingScope::ObjectPrescan { seed_extruder, .. } => seed_extruder.is_some(),
        OrderingScope::All => false,
    };
    let collected = collect_layers(traversal, objects, support, &[], scope)?;
    finish_layers(traversal, collected, seeded, None)
}

fn collect_layers(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    brim: &[Option<BeltBrimPlan>],
    scope: OrderingScope,
) -> Result<CollectedLayers, crate::SliceError> {
    let scoped_object = match scope {
        OrderingScope::All => None,
        OrderingScope::Object { object, .. } | OrderingScope::ObjectPrescan { object, .. } => {
            Some(object)
        }
    };
    let mut layers = match scoped_object {
        Some(object) => initialize_layers_scoped(
            traversal,
            support,
            brim.get(object).and_then(Option::as_ref),
            object,
        ),
        None => initialize_layers(traversal, support, brim),
    };
    let mut mixed = mixed::MixedFilaments::from_config(traversal);
    let per_part = mixed.has_volume_runs();
    let candidates = collect::print_extruders(traversal);
    let per_layer_extruder_switches = if scoped_object.is_some() {
        Vec::new()
    } else {
        custom_gcodes::multi_as_single_switches(traversal)
    };
    let mut object_bottom_z = 0.0;
    let mut max_object_layer_height = 0.0_f64;
    let object_range = match scoped_object {
        Some(object) => object..object + 1,
        None => 0..objects.len(),
    };
    for object in object_range {
        let options = collect::object_options(traversal, object);
        max_object_layer_height = max_object_layer_height.max(options.layer_height.0);
        // `sort_and_build_data(Print)` retains the last object's first extrusion
        // bottom; the scoped overload uses the object's front layer bottom
        // (`ToolOrdering.cpp:491`).
        if scoped_object.is_some() {
            object_bottom_z = traversal.objects[object]
                .physical_layers()
                .first()
                .map_or(0.0, |physical| physical.print_z - physical.height);
        } else if let Some((physical, _)) = traversal.objects[object]
            .physical_layers()
            .iter()
            .zip(&objects[object])
            .find(|(_, layer)| {
                layer
                    .islands
                    .iter()
                    .any(|island| !island.entities.is_empty())
            })
        {
            object_bottom_z = physical.print_z - physical.height;
        }
        let mut switch_index = 0;
        let mut extruder_override = None;
        for (local, (physical, layer)) in traversal.objects[object]
            .physical_layers()
            .iter()
            .zip(&objects[object])
            .enumerate()
        {
            while switch_index < per_layer_extruder_switches.len()
                && per_layer_extruder_switches[switch_index].0 < physical.print_z + 1e-4
            {
                extruder_override = (per_layer_extruder_switches[switch_index].1 != 0)
                    .then_some(per_layer_extruder_switches[switch_index].1);
                switch_index += 1;
            }
            let target = layer_index(&layers, physical.print_z);
            layers[target].extruder_override = extruder_override.map(|id| id - 1);
            let before = layers[target].extruders.len();
            collect::object(
                &mut layers[target],
                layer,
                traversal,
                object,
                extruder_override,
            );
            mixed.record_object(object, target, &layers[target].extruders[before..]);
            if per_part {
                mixed.record_volumes(object, (local, target), traversal.objects[object].regions());
            }
        }
        for layer in &support[object] {
            let target = layer_index(&layers, layer.print_z);
            collect::support(
                &mut layers[target],
                layer.support_fills.iter().map(|entity| entity.role()),
                options,
                traversal,
                &candidates,
            );
        }
        if let Some(Some(brim)) = brim.get(object) {
            initialize::collect_belt_brim(&mut layers, brim);
        }
        for layer in &mut layers {
            layer.extruders.sort_unstable();
            layer.extruders.dedup();
            if layer.extruders.is_empty() && layer.has_object {
                layer.extruders.push(0);
            }
        }
    }
    first_layer::resolve_tools(&mut layers, traversal, scope)?;
    let used_mixed_filaments = mixed.resolve(&mut layers, traversal);
    Ok(CollectedLayers {
        layers,
        object_bottom_z,
        max_object_layer_height,
        used_mixed_filaments,
    })
}
