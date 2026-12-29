//! Single pass of `ToolOrdering.cpp:2858-3095` filament grouping and map write-back.

use super::super::layered_group::LayeredNozzleGroupResult;
use super::super::{LayerTools, NozzleGroup, ToolOrdering};
use super::filament_group;
use super::manual_nozzle;
mod validation;
use crate::project_slice::belt::brim::BeltBrimPlan;
use crate::project_slice::gcode_emit::layers::Instance;
use crate::project_slice::island_print_order::OrderedExtrusionLayer;
use crate::project_slice::prepare_infill::horizontal_shell_propagation::PreparedPostHorizontalShellPropagation;
use crate::project_slice::support_material::InstalledSupportLayer;
use crate::{
    ProcessPrintSequence, ProjectFilamentMapMode, ProjectSettings, SliceError,
    options::{
        StaticFilamentMapInput, filament_map_recommend, refresh_filament_map,
        update_static_filament_maps, write_config_block,
    },
};
use validation::{grouping_error, validate_master_head};

pub(super) struct Context<'a> {
    pub(super) objects: &'a [Vec<OrderedExtrusionLayer>],
    pub(super) support: &'a [Vec<InstalledSupportLayer>],
    pub(super) brim: &'a [Option<BeltBrimPlan>],
    pub(super) instances: &'a [Vec<Instance>],
    pub(super) is_bbl: bool,
    pub(super) multiple_nozzles: bool,
    pub(super) used_mixed: &'a [usize],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Full,
    Listing,
    Static,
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
    pub(super) static_layered_group: Option<LayeredNozzleGroupResult>,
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
    mode: Mode,
) -> Result<PassResult, SliceError> {
    if mode == Mode::Static {
        return Ok(static_map(horizontal, layers));
    }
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
    let listing = if mode == Mode::Listing && sequential && !regroup {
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
        static_layered_group: None,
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

fn static_map(
    horizontal: &PreparedPostHorizontalShellPropagation,
    layers: &[LayerTools],
) -> PassResult {
    let traversal = &horizontal.predecessor;
    let current = &traversal.resolved.views.full;
    let used = used_filaments(layers);
    let nozzles = super::super::nozzle_group::static_groups(current);
    let map = current
        .project
        .gcode
        .filament_map
        .0
        .iter()
        .map(|value| value.0 - 1)
        .collect::<Vec<_>>();
    let static_layered_group = LayeredNozzleGroupResult::single(map, &nozzles, &used);
    PassResult {
        used,
        nozzle_groups: None,
        dynamic_order: None,
        scoped_orderings: Vec::new(),
        sequential_dynamic_multi: false,
        manual_group: None,
        assignments_published: false,
        published_maps: None,
        static_layered_group,
    }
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

fn used_filaments(layers: &[LayerTools]) -> Vec<usize> {
    let mut used = layers
        .iter()
        .flat_map(|layer| layer.extruders.iter().copied())
        .collect::<Vec<_>>();
    used.sort_unstable();
    used.dedup();
    used
}
