//! Single pass of `ToolOrdering.cpp:2858-3095` filament grouping and map write-back.

use super::super::{LayerTools, NozzleGroup, ToolOrdering};
use super::filament_group;
use super::manual_nozzle;
use crate::project_slice::belt::brim::BeltBrimPlan;
use crate::project_slice::gcode_emit::layers::Instance;
use crate::project_slice::island_print_order::OrderedExtrusionLayer;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::project_slice::prepare_infill::horizontal_shell_propagation::PreparedPostHorizontalShellPropagation;
use crate::project_slice::support_material::InstalledSupportLayer;
use crate::{
    ProcessPrintSequence, ProjectFilamentMapMode, ProjectSettings, SliceError,
    options::{
        StaticFilamentMapInput, filament_map_recommend, refresh_filament_map,
        update_static_filament_maps, write_config_block,
    },
};

pub(super) struct Context<'a> {
    pub(super) objects: &'a [Vec<OrderedExtrusionLayer>],
    pub(super) support: &'a [Vec<InstalledSupportLayer>],
    pub(super) brim: &'a [Option<BeltBrimPlan>],
    pub(super) instances: &'a [Vec<Instance>],
    pub(super) is_bbl: bool,
    pub(super) multiple_nozzles: bool,
    pub(super) used_mixed: &'a [usize],
}

pub(super) struct PassResult {
    pub(super) used: Vec<usize>,
    pub(super) nozzle_groups: Option<Vec<NozzleGroup>>,
    pub(super) dynamic_order: Option<filament_group::DynamicOrder>,
    pub(super) scoped_orderings: Vec<ToolOrdering>,
    pub(super) sequential_dynamic_multi: bool,
    pub(super) manual_group: Option<manual_nozzle::Grouping>,
    pub(super) assignments_published: bool,
    pub(super) published_maps: Option<crate::project::effective_config::types::ManualNozzleMaps>,
}

impl PassResult {
    pub(super) fn dynamic_for_global(&self) -> Option<&[Vec<usize>]> {
        if self.sequential_dynamic_multi {
            None
        } else {
            self.dynamic_order
                .as_ref()
                .map(|order| order.sequences.as_slice())
        }
    }
}

pub(super) fn run(
    horizontal: &mut PreparedPostHorizontalShellPropagation,
    layers: &[LayerTools],
    context: &Context<'_>,
    regroup: bool,
) -> Result<PassResult, SliceError> {
    let traversal = &mut horizontal.predecessor;
    let mut used = used_filaments(layers);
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
    if manual_group
        .as_ref()
        .is_some_and(|group| group.groups.is_empty())
    {
        filament_group::validate_auto_nozzle_inventory(
            current,
            &traversal.project.documents().project_settings_raw,
            traversal.project.first_plate_id(),
        )?;
    }
    let automatic = if manual_group.is_none() {
        let scope = filament_group::check_scope(
            current,
            &traversal.project.documents().project_settings_raw,
            &used,
            traversal.objects.len(),
            (context.is_bbl, context.multiple_nozzles),
        )?;
        let dynamic = filament_group::is_dynamic_requested(
            current,
            &traversal.project.documents().project_settings_raw,
            &used,
        )?;
        scope || dynamic
    } else {
        false
    };
    validate_master_head(
        traversal,
        &used,
        (context.is_bbl, context.multiple_nozzles),
        (manual_group.is_some(), automatic),
    )?;
    let sequential = current.process.print.print_sequence == ProcessPrintSequence::ByObject;
    // Print.cpp:3683-3696: one per-instance listing pass feeds the early
    // grouping and both published filament lists.
    let listing = if sequential && !regroup {
        Some(super::super::listing(
            traversal,
            context.objects,
            context.support,
            (context.brim, context.instances),
        )?)
    } else {
        None
    };
    let grouping_layers = listing.as_ref().map_or(layers, |l| l.layers.as_slice());
    if let Some(listing) = &listing {
        used = listing.used.clone();
    }
    let tpu_split_map = if manual_group.is_none() && !context.multiple_nozzles {
        filament_map_recommend::used_tpu_map(current, &used, context.is_bbl)
    } else {
        None
    };
    let publish = should_publish(
        current,
        traversal.objects.len(),
        (sequential, automatic, context.is_bbl),
        (manual_group.is_some(), tpu_split_map.is_some()),
    );
    if let Some(listing) = &listing {
        traversal.resolved.slice_used_filaments = listing.used.clone();
        traversal.resolved.slice_first_layer_filaments = listing.first.clone();
    }
    let mut result = PassResult {
        used,
        nozzle_groups: None,
        dynamic_order: None,
        scoped_orderings: Vec::new(),
        sequential_dynamic_multi: false,
        manual_group,
        assignments_published: false,
        published_maps: None,
    };
    if publish || sequential {
        publish_maps(
            horizontal,
            grouping_layers,
            context,
            (sequential, automatic, regroup, publish),
            (tpu_split_map.as_ref(), &mut result),
        )?;
    }
    Ok(result)
}

fn should_publish(
    current: &ProjectSettings,
    object_count: usize,
    (sequential, automatic, is_bbl): (bool, bool, bool),
    (is_manual_group, has_tpu_split): (bool, bool),
) -> bool {
    let single_head_auto = !is_manual_group
        && current.project.print.nozzle_diameter.0.len() == 1
        && current.project.gcode.filament_map_mode != ProjectFilamentMapMode::Manual;
    // Print.cpp:3704–3739 publishes static automatic maps in by-object mode.
    let non_bbl_multi_head_auto = !is_bbl
        && current.project.print.nozzle_diameter.0.len() > 1
        && matches!(
            current.project.gcode.filament_map_mode,
            ProjectFilamentMapMode::AutoForFlush | ProjectFilamentMapMode::AutoForMatch
        );
    !sequential
        || object_count == 1
        || automatic
        || single_head_auto
        || non_bbl_multi_head_auto
        || has_tpu_split
}

fn validate_master_head(
    traversal: &PreparedPostClassicTraversal,
    used: &[usize],
    (is_bbl, multiple_nozzles): (bool, bool),
    (is_manual_group, automatic): (bool, bool),
) -> Result<(), SliceError> {
    let current = &traversal.resolved.views.full;
    let master = current.printer.gcode.master_extruder_id.0;
    let head_count = current.project.print.nozzle_diameter.0.len();
    let master_in_range = master >= 1 && usize::try_from(master).is_ok_and(|id| id <= head_count);
    if master_in_range {
        return Ok(());
    }
    let plate_index = traversal.project.first_plate_id();
    // ToolOrdering.cpp:1770-1797: Manual/Nozzle Manual return before the
    // master-seeded map, and the context at :1807 handles several nozzles;
    // only the one-nozzle Auto path passes an unchecked master nozzle id.
    // BBL reaches the printable check at :3094 and returns its clean error.
    let native_auto_single_nozzle = !is_bbl
        && !multiple_nozzles
        && head_count == 1
        && !is_manual_group
        && current.project.gcode.filament_map_mode != ProjectFilamentMapMode::Manual;
    if native_auto_single_nozzle {
        return Err(SliceError::slicing(
            current,
            plate_index,
            "master_extruder_id out of range",
            super::super::export_started(current),
        ));
    }
    if is_bbl
        && !is_manual_group
        && !automatic
        && current.project.gcode.filament_map_mode != ProjectFilamentMapMode::Manual
        && let Err((filament_id, filament_type, extruder)) =
            filament_map_recommend::check_filament_printable_with_extruders(
                current,
                used,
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
    Ok(())
}

fn publish_maps(
    horizontal: &mut PreparedPostHorizontalShellPropagation,
    grouping_layers: &[LayerTools],
    context: &Context<'_>,
    (sequential, automatic, regroup, write_back): (bool, bool, bool, bool),
    (tpu_split_map, result): (Option<&crate::OrcaInts>, &mut PassResult),
) -> Result<(), SliceError> {
    let traversal = &mut horizontal.predecessor;
    let saved_applied = regroup
        .then(|| traversal.resolved.views.applied_filament_map.clone())
        .flatten();
    let changed = tpu_split_map
        .is_some_and(|map| *map != traversal.resolved.views.full.project.gcode.filament_map);
    // ToolOrdering.cpp:3054–3084 also writes static maps in Manual mode.
    let static_views = if let Some(group) = &result.manual_group {
        result.published_maps = Some(group.maps.clone());
        if write_back {
            group.write_back(
                &mut traversal.resolved.filament_variant_checkpoint,
                &traversal.resolved.views.full,
                &traversal.project.documents().project_settings_raw,
                &result.used,
            )?
        } else {
            None
        }
    } else if automatic {
        Some(super::apply_automatic(
            horizontal,
            grouping_layers,
            context,
            sequential,
            result,
        )?)
    } else {
        let output = update_static_filament_maps(StaticFilamentMapInput {
            checkpoint: &mut traversal.resolved.filament_variant_checkpoint,
            current: &traversal.resolved.views.full,
            raw: &traversal.project.documents().project_settings_raw,
            used: &result.used,
            is_bbl: context.is_bbl,
            tpu_split_map,
            write_back,
        })?;
        if let Some(output) = &output {
            result.published_maps = Some(output.published.clone());
        }
        output.and_then(|output| output.views)
    };
    let traversal = &mut horizontal.predecessor;
    result.assignments_published = static_views.is_some() || result.published_maps.is_some();
    let mut refresh_block = false;
    if static_views.is_some()
        || changed
        || (result.manual_group.is_none()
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
        let given = std::mem::take(&mut traversal.resolved.views.given);
        let mut views = if let Some(views) = static_views {
            views
        } else {
            refresh_filament_map(
                &traversal.resolved.filament_variant_checkpoint,
                &traversal.resolved.views.full.project.gcode.filament_map,
                &traversal.resolved.views.full,
                &traversal.project.documents().project_settings_raw,
            )?
        };
        if views.applied_filament_map.is_some()
            && let Some(applied) = saved_applied
        {
            views.applied_filament_map = Some(applied);
        }
        views.given = given;
        traversal.resolved.views = views;
        refresh_block = true;
    }
    if let Some(maps) = result.published_maps.take() {
        traversal.resolved.published_maps = Some(maps);
    }
    let single_object = traversal.objects.len() == 1;
    let settings = &traversal.resolved.views.full;
    if write_back
        && (!sequential || single_object)
        && result.dynamic_order.is_none()
        && let Err((filament_id, filament_type, extruder)) =
            filament_map_recommend::check_filament_printable_after_group(
                settings,
                &result.used,
                context.is_bbl,
            )
    {
        return Err(grouping_error(
            settings,
            traversal.project.first_plate_id(),
            filament_id,
            filament_type.to_owned(),
            extruder,
        ));
    }
    if refresh_block {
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
    Ok(())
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
