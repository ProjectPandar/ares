//! ToolOrdering.cpp:1278-1316: actual layer usage precedes grouping and reorder.
use super::{LayerTools, OrderingScope, RaftSchedule, ToolOrdering, collect_layers, finish_layers};
use crate::project_slice::gcode_emit::layers::Instance;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
#[path = "filament_group/mod.rs"]
pub(super) mod filament_group;
mod geometry;
mod manual_nozzle;
use crate::project_slice::gcode_emit::wipe_tower::estimate::config::DynamicPrintConfig;
use crate::{
    ProcessPrintSequence, ProjectFilamentMapMode, ProjectSettings, SliceError,
    options::{
        StaticFilamentMapInput, filament_map_recommend, refresh_filament_map,
        update_static_filament_maps, write_config_block,
    },
    project_slice::{
        belt::brim::BeltBrimPlan, island_print_order::OrderedExtrusionLayer,
        prepare_infill::horizontal_shell_propagation::PreparedPostHorizontalShellPropagation,
        support_material::InstalledSupportLayer,
    },
};
use geometry::geometric_unprintables;

pub(in crate::project_slice::gcode_emit) fn build_recommended(
    horizontal: &mut PreparedPostHorizontalShellPropagation,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    raft: Option<&RaftSchedule>,
    (brim, instances): (&[Option<BeltBrimPlan>], &[Vec<Instance>]),
) -> Result<(ToolOrdering, Vec<ToolOrdering>), SliceError> {
    let traversal = &mut horizontal.predecessor;
    let collected = collect_layers(
        traversal,
        objects,
        support,
        (raft, brim),
        OrderingScope::All,
    )?;
    let layers = &collected.layers;
    let mut used = used_filaments(layers);
    let is_bbl = crate::print::validate::project_is_bbl(
        &traversal.resolved.views.full,
        &traversal.project.documents().project_settings_raw,
        None,
    )?;
    let multiple_nozzles = traversal
        .project
        .documents()
        .project_settings_raw
        .get("extruder_max_nozzle_count")
        .and_then(|value| value.token())
        .is_some_and(|wire| {
            wire.split([';', ','])
                .any(|count| count.parse::<i32>().is_ok_and(|value| value > 1))
        });
    let current = &traversal.resolved.views.full;
    let manual_group = (current.project.gcode.filament_map_mode
        == ProjectFilamentMapMode::NozzleManual)
        .then(|| {
            manual_nozzle::Grouping::resolve(
                current,
                &traversal.project.documents().project_settings_raw,
                &used,
            )
        });
    let automatic = manual_group.is_none()
        && filament_group::check_scope(
            current,
            &traversal.project.documents().project_settings_raw,
            &used,
            traversal.objects.len(),
            (is_bbl, multiple_nozzles),
        )?;
    let master = current.printer.gcode.master_extruder_id.0;
    let head_count = current.project.print.nozzle_diameter.0.len();
    let master_in_range = master >= 1 && usize::try_from(master).is_ok_and(|id| id <= head_count);
    if !master_in_range {
        let plate_index = traversal.project.first_plate_id();
        // ToolOrdering.cpp:1770-1797: Manual/Nozzle Manual return before the
        // master-seeded map, and the context at :1807 handles several nozzles;
        // only the one-nozzle Auto path passes an unchecked master nozzle id.
        // BBL reaches the printable check at :3094 and returns its clean error.
        let native_auto_single_nozzle = !is_bbl
            && !multiple_nozzles
            && head_count == 1
            && manual_group.is_none()
            && current.project.gcode.filament_map_mode != ProjectFilamentMapMode::Manual;
        if native_auto_single_nozzle {
            return Err(SliceError::slicing(
                current,
                plate_index,
                "master_extruder_id out of range",
            ));
        }
        if is_bbl
            && manual_group.is_none()
            && !automatic
            && current.project.gcode.filament_map_mode != ProjectFilamentMapMode::Manual
            && let Err((filament_id, filament_type, extruder)) =
                filament_map_recommend::check_filament_printable_with_extruders(
                    current,
                    &used,
                    is_bbl,
                    |_| -1,
                )
        {
            return Err(grouping_error(
                current,
                plate_index,
                filament_id,
                filament_type.to_owned(),
                extruder,
            ));
        }
    }
    let sequential = current.process.print.print_sequence == ProcessPrintSequence::ByObject;
    let tpu_split_candidate = manual_group.is_none()
        && !multiple_nozzles
        && filament_map_recommend::used_tpu_map(current, &used, is_bbl).is_some();
    let sequential_layers =
        ((automatic || tpu_split_candidate) && sequential && traversal.objects.len() > 1)
            .then(|| sequential_filament_layers(traversal, objects, support, raft, instances))
            .transpose()?;
    let grouping_layers = sequential_layers.as_deref().unwrap_or(layers);
    if sequential_layers.is_some() {
        used = used_filaments(grouping_layers);
    }
    let tpu_split_map = if manual_group.is_none() && !multiple_nozzles {
        filament_map_recommend::used_tpu_map(current, &used, is_bbl)
    } else {
        None
    };
    let mut nozzle_groups = None;
    let mut assignments_published = false;
    let mut dynamic_order = None;
    let mut scoped_orderings = Vec::new();
    let mut sequential_dynamic_multi = false;
    let single_head_auto = manual_group.is_none()
        && current.project.print.nozzle_diameter.0.len() == 1
        && current.project.gcode.filament_map_mode != ProjectFilamentMapMode::Manual;
    // Print.cpp:3704–3739 publishes static automatic maps in by-object mode.
    let non_bbl_multi_head_auto = !is_bbl
        && current.project.print.nozzle_diameter.0.len() > 1
        && matches!(
            current.project.gcode.filament_map_mode,
            ProjectFilamentMapMode::AutoForFlush | ProjectFilamentMapMode::AutoForMatch
        );
    if !sequential
        || traversal.objects.len() == 1
        || automatic
        || single_head_auto
        || non_bbl_multi_head_auto
        || tpu_split_map.is_some()
    {
        let changed = tpu_split_map
            .as_ref()
            .is_some_and(|map| *map != current.project.gcode.filament_map);
        // ToolOrdering.cpp:3054–3084 also writes static maps in Manual mode.
        let static_views = if let Some(group) = &manual_group {
            group.write_back(
                &mut traversal.resolved.filament_variant_checkpoint,
                &traversal.resolved.views.full,
                &used,
            )?
        } else if automatic {
            let config = DynamicPrintConfig::new(&traversal.resolved.views.full)?;
            let (config, dynamic_enabled) = filament_group::update_dynamic_options(
                &traversal.resolved.views.full,
                &traversal.project.documents().project_settings_raw,
                config,
                &used,
            )?;
            let geometry =
                geometric_unprintables(&horizontal.objects, traversal, objects, &config)?;
            let sequential_dynamic = sequential && dynamic_enabled;
            sequential_dynamic_multi = sequential_dynamic && traversal.objects.len() > 1;
            let applied = if sequential_dynamic {
                let planned = filament_group::plan_sequential(
                    traversal,
                    objects,
                    support,
                    (raft, brim, instances),
                    (
                        filament_group::Input {
                            settings: &traversal.resolved.views.full,
                            raw: &traversal.project.documents().project_settings_raw,
                            plate_index: traversal.project.first_plate_id(),
                            is_bbl,
                            filaments_by_head: &[],
                        },
                        &traversal.resolved.filament_variant_checkpoint,
                        geometry.clone(),
                        config.clone(),
                        &used,
                    ),
                )?;
                scoped_orderings = planned.scoped_orderings;
                filament_group::apply_planned(
                    &mut traversal.resolved.filament_variant_checkpoint,
                    filament_group::Input {
                        settings: &traversal.resolved.views.full,
                        raw: &traversal.project.documents().project_settings_raw,
                        plate_index: traversal.project.first_plate_id(),
                        is_bbl,
                        // The headless producer has no usable tray records
                        // (OrcaSlicer.cpp:6937–6969, FilamentGroupUtils.cpp:106–155).
                        filaments_by_head: &[],
                    },
                    (grouping_layers, geometry, config, planned.order),
                )?
            } else {
                filament_group::apply(
                    &mut traversal.resolved.filament_variant_checkpoint,
                    filament_group::Input {
                        settings: &traversal.resolved.views.full,
                        raw: &traversal.project.documents().project_settings_raw,
                        plate_index: traversal.project.first_plate_id(),
                        is_bbl,
                        filaments_by_head: &[],
                    },
                    grouping_layers,
                    geometry,
                    config,
                )?
            };
            nozzle_groups = Some(applied.groups);
            dynamic_order = applied.dynamic;
            Some(applied.views)
        } else {
            update_static_filament_maps(StaticFilamentMapInput {
                checkpoint: &mut traversal.resolved.filament_variant_checkpoint,
                current: &traversal.resolved.views.full,
                raw: &traversal.project.documents().project_settings_raw,
                used: &used,
                is_bbl,
                tpu_split_map: tpu_split_map.as_ref(),
            })?
        };
        assignments_published = static_views.is_some();
        if static_views.is_some()
            || changed
            || (manual_group.is_none()
                && traversal
                    .resolved
                    .views
                    .full
                    .project
                    .gcode
                    .filament_map_mode
                    != ProjectFilamentMapMode::Manual
                && traversal.resolved.applied_filament_map
                    != traversal.resolved.views.full.project.gcode.filament_map)
        {
            // Print.cpp:3166-3200 refreshes from the PrintApply.cpp:1165-1172 checkpoint.
            traversal.resolved.views = if let Some(views) = static_views {
                views
            } else {
                refresh_filament_map(
                    &traversal.resolved.filament_variant_checkpoint,
                    &traversal.resolved.views.full.project.gcode.filament_map,
                    &traversal.resolved.views.full,
                    &traversal.project.documents().project_settings_raw,
                )?
            };
            let mut block = Vec::new();
            // The same `GCode.cpp:8342-8346` block, rendered again from the refreshed config:
            // the sliced plate's tower entry.
            write_config_block(
                &traversal.resolved.views,
                (
                    &traversal.project.documents().project_settings_raw,
                    traversal.project.documents().config_composer,
                ),
                traversal.project.current_plate_index(),
                (None, traversal.resolved.is_bbl),
                &mut block,
            )?;
            traversal.config_block = (!block.is_empty()).then_some(block);
        }
        let settings = &traversal.resolved.views.full;
        if let Err((filament_id, filament_type, extruder)) =
            filament_map_recommend::check_filament_printable_after_group(settings, &used, is_bbl)
        {
            return Err(grouping_error(
                settings,
                traversal.project.first_plate_id(),
                filament_id,
                filament_type.to_owned(),
                extruder,
            ));
        }
    }
    let dynamic_for_global = if sequential_dynamic_multi {
        None
    } else {
        dynamic_order
            .as_ref()
            .map(|order| order.sequences.as_slice())
    };
    let mut ordering = finish_layers(traversal, collected, (false, false), dynamic_for_global)?;
    if let Some(group) = manual_group {
        // Print.cpp:3705–3743 also publishes the print-wide result when
        // sequential manual printing skips write-back.
        nozzle_groups = Some(group.groups);
        traversal.resolved.manual_nozzle_maps = Some(group.maps);
        assignments_published = true;
    }
    if let Some(groups) = nozzle_groups {
        ordering.nozzle_groups = groups;
    }
    ordering.layered_group = dynamic_order.map(|order| order.layered);
    traversal.resolved.process_nozzle_assignments = assignments_published.then(|| {
        let nozzle_map = traversal.resolved.manual_nozzle_maps.as_ref().map_or(
            &traversal
                .resolved
                .views
                .full
                .project
                .gcode
                .filament_nozzle_map,
            |maps| &maps.nozzles,
        );
        super::nozzle_group::process_assignments(
            nozzle_map,
            &ordering.nozzle_groups,
            traversal.resolved.logical_filament_count,
        )
    });
    ordering.grouped_filaments = used;
    Ok((ordering, scoped_orderings))
}

fn grouping_error(
    settings: &ProjectSettings,
    plate_index: u32,
    filament_id: usize,
    filament_type: String,
    extruder: i32,
) -> SliceError {
    SliceError::FilamentHeadGrouping {
        filament_id,
        filament_type,
        extruder,
        mode: settings.project.gcode.filament_map_mode,
        plate_index,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
    }
}

fn used_filaments(layers: &[LayerTools]) -> Vec<usize> {
    let mut used = layers
        .iter()
        .flat_map(|layer| layer.extruders.iter().copied())
        .collect::<Vec<_>>();
    used.sort_unstable();
    used.dedup();
    used
}

// Print.cpp:3670–3696 collects the layer tools of each instance in model order.
fn sequential_filament_layers(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    raft: Option<&RaftSchedule>,
    instances: &[Vec<Instance>],
) -> Result<Vec<LayerTools>, SliceError> {
    let mut layers = Vec::new();
    for (object, copies) in instances.iter().enumerate() {
        let object_layers = collect_layers(
            traversal,
            objects,
            support,
            (raft, &[]),
            OrderingScope::Object {
                object,
                seed_extruder: None,
            },
        )?
        .layers;
        for _ in 1..copies.len() {
            layers.extend(object_layers.iter().map(|layer| LayerTools {
                extruders: layer.extruders.clone(),
                ..LayerTools::default()
            }));
        }
        layers.extend(object_layers);
    }
    Ok(layers)
}

// PrintObject.cpp:349–515; Print.cpp:3593–3604. Borrow geometry; keep area limits separate.
