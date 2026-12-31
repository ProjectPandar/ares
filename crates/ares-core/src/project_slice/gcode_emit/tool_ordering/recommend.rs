//! ToolOrdering.cpp:445-476,1278-1316: actual layer usage precedes grouping and reorder,
//! with a second grouping + reorder pass when `insert_wipe_tower_extruder` adds a tool.
use super::{
    LayerTools, OrderingScope, ToolOrdering, apply_reorder, collect_layers, finalize_ordering,
    max_layer_height, mixed, partitions, reorder,
};
use crate::SliceError;
use crate::project_slice::gcode_emit::layers::Instance;
use crate::project_slice::gcode_emit::wipe_tower::estimate::config::DynamicPrintConfig;
use crate::project_slice::{
    belt::brim::BeltBrimPlan, island_print_order::OrderedExtrusionLayer,
    prepare_infill::horizontal_shell_propagation::PreparedPostHorizontalShellPropagation,
    support_material::InstalledSupportLayer,
};
use geometry::geometric_unprintables;

#[path = "filament_group/mod.rs"]
pub(super) mod filament_group;
mod geometry;
mod group_pass;
mod manual_nozzle;

fn context<'a>(
    horizontal: &PreparedPostHorizontalShellPropagation,
    objects: &'a [Vec<OrderedExtrusionLayer>],
    support: &'a [Vec<InstalledSupportLayer>],
    (brim, instances): (&'a [Option<BeltBrimPlan>], &'a [Vec<Instance>]),
    used_mixed: &'a [usize],
) -> Result<group_pass::Context<'a>, SliceError> {
    let is_bbl = crate::print::validate::project_is_bbl(
        &horizontal.predecessor.resolved.views.full,
        &horizontal
            .predecessor
            .project
            .documents()
            .project_settings_raw,
        None,
    )?;
    let multiple_nozzles = horizontal
        .predecessor
        .project
        .documents()
        .project_settings_raw
        .get("extruder_max_nozzle_count")
        .and_then(|value| value.token())
        .is_some_and(|wire| {
            wire.split([';', ','])
                .any(|count| count.parse::<i32>().is_ok_and(|value| value > 1))
        });
    Ok(group_pass::Context {
        objects,
        support,
        brim,
        instances,
        is_bbl,
        multiple_nozzles,
        used_mixed,
    })
}

fn build_ordering_fields(
    horizontal: &mut PreparedPostHorizontalShellPropagation,
    pass: group_pass::PassResult,
    ordering: &mut ToolOrdering,
) {
    let traversal = &mut horizontal.predecessor;
    let group_pass::PassResult {
        used,
        nozzle_groups,
        dynamic_order,
        manual_group,
        mut assignments_published,
        ..
    } = pass;
    let mut nozzle_groups = nozzle_groups;
    let mut manual_empty = false;
    if let Some(group) = manual_group {
        manual_empty = group.groups.is_empty();
        nozzle_groups = Some(group.groups);
        if traversal.resolved.published_maps.is_none() {
            traversal.resolved.published_maps = Some(group.maps);
        }
        assignments_published = true;
    }
    if let Some(groups) = nozzle_groups {
        ordering.nozzle_groups = groups;
    }
    ordering.layered_group = dynamic_order
        .map(|order| order.layered)
        .or_else(|| manual_empty.then(Default::default));
    traversal.resolved.process_nozzle_assignments = assignments_published.then(|| {
        let nozzle_map = traversal.resolved.published_maps.as_ref().map_or(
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
}
pub(in crate::project_slice::gcode_emit) fn process_sequential_grouping(
    horizontal: &mut PreparedPostHorizontalShellPropagation,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    (brim, instances): (&[Option<BeltBrimPlan>], &[Vec<Instance>]),
    ordering: &mut ToolOrdering,
) -> Result<Vec<ToolOrdering>, SliceError> {
    let used_mixed = ordering.used_mixed_filaments.clone();
    let context = context(horizontal, objects, support, (brim, instances), &used_mixed)?;
    let layers = std::mem::take(&mut ordering.layers);
    let mut pass = group_pass::run(
        horizontal,
        &layers,
        &context,
        false,
        group_pass::Mode::Listing,
    )?;
    ordering.layers = layers;
    let scoped_orderings = std::mem::take(&mut pass.scoped_orderings);
    build_ordering_fields(horizontal, pass, ordering);
    Ok(scoped_orderings)
}

pub(in crate::project_slice::gcode_emit) fn build_recommended(
    horizontal: &mut PreparedPostHorizontalShellPropagation,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    (brim, instances): (&[Option<BeltBrimPlan>], &[Vec<Instance>]),
    record_moves: bool,
) -> Result<(ToolOrdering, Vec<ToolOrdering>, bool), SliceError> {
    let collected = collect_layers(
        &horizontal.predecessor,
        objects,
        support,
        brim,
        OrderingScope::All,
    )?;
    let used_mixed = collected.used_mixed_filaments.clone();
    let context = context(horizontal, objects, support, (brim, instances), &used_mixed)?;
    let sequential = horizontal
        .predecessor
        .resolved
        .views
        .full
        .process
        .print
        .print_sequence
        == crate::ProcessPrintSequence::ByObject;
    let tower_planned = super::super::wipe_tower::requested(
        &horizontal.predecessor.resolved.views.full,
        context.is_bbl,
    )
    .is_some();
    let needs_sequential_listing = sequential && tower_planned;
    let mode = if sequential && !tower_planned {
        group_pass::Mode::Listing
    } else {
        group_pass::Mode::Full
    };
    let mut layers = collected.layers;
    let root_sequences = super::layer_sequences(&layers);
    let mut pass = group_pass::run(horizontal, &layers, &context, false, mode)?;
    let mut saved_diagnostics = std::mem::take(&mut pass.diagnostics);
    apply_reorder(
        &mut layers,
        &horizontal.predecessor,
        false,
        pass.dynamic_for_global(),
    )?;
    let mut current_sequences = super::layer_sequences(&layers);
    mixed::enforce_component_order(&mut layers);
    let max_height = max_layer_height(
        &horizontal.predecessor.resolved.views.full,
        collected.max_object_layer_height,
    );
    partitions::fill(
        &mut layers,
        &horizontal.predecessor.resolved.views.full,
        collected.object_bottom_z,
        max_height,
    );
    // ToolOrdering.cpp:468-475: when the dedicated wipe-tower filament is
    // inserted into any layer, re-run grouping, map write-back, and reorder.
    if partitions::insert_extruder(&mut layers, &horizontal.predecessor.resolved.views.full) {
        pass = group_pass::run(horizontal, &layers, &context, true, mode)?;
        saved_diagnostics.append(&mut pass.diagnostics);
        apply_reorder(
            &mut layers,
            &horizontal.predecessor,
            false,
            pass.dynamic_for_global(),
        )?;
        current_sequences = super::layer_sequences(&layers);
        mixed::enforce_component_order(&mut layers);
        let max_height = max_layer_height(
            &horizontal.predecessor.resolved.views.full,
            collected.max_object_layer_height,
        );
        partitions::fill(
            &mut layers,
            &horizontal.predecessor.resolved.views.full,
            collected.object_bottom_z,
            max_height,
        );
    }
    let traversal = &mut horizontal.predecessor;
    let prime_type2 = super::super::wipe_tower::requested(
        &traversal.resolved.views.full,
        super::super::tags::Tags::of(traversal).is_bbl(),
    ) == Some(crate::WipeTowerType::Type2);
    let mut ordering = finalize_ordering(
        traversal,
        layers,
        collected.used_mixed_filaments,
        prime_type2,
    );
    ordering.saved_diagnostics = saved_diagnostics;
    let scoped_orderings = std::mem::take(&mut pass.scoped_orderings);
    build_ordering_fields(horizontal, pass, &mut ordering);
    if record_moves {
        let best = if horizontal
            .predecessor
            .resolved
            .views
            .full
            .project
            .gcode
            .filament_map_mode
            != crate::ProjectFilamentMapMode::AutoForFlush
            && horizontal
                .predecessor
                .resolved
                .views
                .full
                .project
                .print
                .nozzle_diameter
                .0
                .len()
                > 1
        {
            let root_layers = super::layers_from_sequences(&root_sequences);
            best_grouping(horizontal, &context, &root_layers)?
        } else {
            None
        };
        let traversal = &horizontal.predecessor;
        super::compute_filament_change_stats(
            &mut ordering,
            traversal,
            current_sequences,
            root_sequences,
            best,
        )?;
    }
    Ok((ordering, scoped_orderings, needs_sequential_listing))
}

type BestGrouping = (
    super::layered_group::LayeredNozzleGroupResult,
    Vec<Vec<usize>>,
);

fn maps_from_settings(settings: &crate::ProjectSettings, total: usize) -> Vec<usize> {
    (0..total)
        .map(|id| {
            settings
                .project
                .gcode
                .filament_map
                .0
                .get(id)
                .map_or(0, |value| value.0.saturating_sub(1) as usize)
        })
        .collect()
}

fn best_grouping(
    horizontal: &mut PreparedPostHorizontalShellPropagation,
    context: &group_pass::Context<'_>,
    layers: &[LayerTools],
) -> Result<Option<BestGrouping>, SliceError> {
    let saved_resolved = horizontal.predecessor.resolved.clone();
    let saved_block = horizontal.predecessor.config_block.clone();
    {
        let traversal = &mut horizontal.predecessor;
        for config in [
            &mut traversal.resolved.views.full,
            &mut traversal.resolved.filament_variant_checkpoint,
        ] {
            config.project.gcode.filament_map_mode = crate::ProjectFilamentMapMode::AutoForFlush;
        }
    }
    let pass = match group_pass::run(horizontal, layers, context, false, group_pass::Mode::Full) {
        Ok(pass) => pass,
        Err(error) => {
            horizontal.predecessor.resolved = saved_resolved;
            horizontal.predecessor.config_block = saved_block;
            return Err(error);
        }
    };
    let traversal = &horizontal.predecessor;
    let settings = &traversal.resolved.views.full;
    let total = settings.filament.gcode.filament_colour.0.len();
    let published = traversal.resolved.published_maps.clone();
    let best = if let Some(dynamic) = &pass.dynamic_order {
        Some((dynamic.layered.clone(), dynamic.sequences.clone()))
    } else {
        let groups = pass
            .nozzle_groups
            .clone()
            .unwrap_or_else(|| super::nozzle_group::static_groups(settings));
        let group = published.as_ref().and_then(|maps| {
            super::group_result_from_maps(
                &groups,
                maps.nozzles.0.iter().take(total).map(|value| value.0),
                &pass.used,
            )
        });
        let maps = if let Some(maps) = &published {
            maps.extruders
                .0
                .iter()
                .take(total)
                .map(|value| value.0.saturating_sub(1) as usize)
                .collect::<Vec<_>>()
        } else {
            maps_from_settings(settings, total)
        };
        let sequences = reorder::sequences_for_maps(layers, traversal, false, Some(&maps))?;
        group.map(|group| (group, sequences))
    };
    horizontal.predecessor.resolved = saved_resolved;
    horizontal.predecessor.config_block = saved_block;
    Ok(best)
}

fn filament_usage_types(
    traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
) -> Vec<filament_group::FilamentUsageType> {
    use filament_group::FilamentUsageType;
    let raw = &traversal.project.documents().project_settings_raw;
    let token = |value: Option<&crate::project::raw_settings::RawConfigValue>| {
        value
            .into_iter()
            .flat_map(|value| {
                (0..value.len()).map(move |index| {
                    value
                        .element(index)
                        .and_then(|v| v.token())
                        .unwrap_or_default()
                })
            })
            .collect::<Vec<_>>()
    };
    let mixed: Vec<bool> = token(raw.get("filament_is_mixed"))
        .iter()
        .map(|flag| matches!(flag.as_str(), "1" | "true"))
        .collect();
    let components = token(raw.get("filament_mixed_components"));
    let expand = |filaments: Vec<usize>| -> Vec<usize> {
        let ids = filaments.iter().map(|&id| id as u32).collect::<Vec<_>>();
        crate::project_slice::gcode_emit::wipe_tower_estimate::expand_mixed_filaments(
            &ids,
            &mixed,
            &components,
        )
        .into_iter()
        .map(|id| id as usize)
        .collect()
    };
    let logical = traversal.resolved.logical_filament_count;
    let object_filaments = crate::project_slice::extruders::collect_object_filaments(
        traversal.project.objects(),
        &traversal.resolved.objects,
        logical,
    );
    let mut model = std::collections::BTreeSet::new();
    let mut support = std::collections::BTreeSet::new();
    for (index, objects) in object_filaments.into_iter().enumerate() {
        model.extend(expand(objects));
        if let Some(resolved) = traversal.resolved.objects.get(index) {
            let selectors = [
                resolved.object.support_filament.0,
                resolved.object.support_interface_filament.0,
            ];
            let ids = selectors
                .into_iter()
                .filter(|&id| id >= 1)
                .map(|id| (id - 1) as usize)
                .collect();
            support.extend(expand(ids));
        }
    }
    let total = traversal
        .resolved
        .views
        .full
        .filament
        .gcode
        .filament_colour
        .0
        .len();
    (0..total)
        .map(|index| {
            let is_model = model.contains(&index);
            let is_support = support.contains(&index);
            if is_model && is_support {
                FilamentUsageType::Hybrid
            } else if is_support {
                FilamentUsageType::SupportOnly
            } else {
                FilamentUsageType::ModelOnly
            }
        })
        .collect()
}

fn apply_automatic(
    horizontal: &mut PreparedPostHorizontalShellPropagation,
    grouping_layers: &[LayerTools],
    context: &group_pass::Context<'_>,
    sequential: bool,
    result: &mut group_pass::PassResult,
) -> Result<crate::options::project_config_views::ProjectConfigViews, SliceError> {
    let traversal = &mut horizontal.predecessor;
    let sequential_multi_object = sequential && context.objects.len() > 1;
    let config = DynamicPrintConfig::new(&traversal.resolved.views.full)?;
    let (config, dynamic_enabled) = filament_group::update_dynamic_options(
        &traversal.resolved.views.full,
        &traversal.project.documents().project_settings_raw,
        config,
        &result.used,
        context.used_mixed,
    )?;
    let geometry =
        geometric_unprintables(&horizontal.objects, traversal, context.objects, &config)?;
    let usage_types = filament_usage_types(traversal);
    let sequential_dynamic = sequential && dynamic_enabled;
    result.sequential_dynamic_multi = sequential_dynamic && traversal.objects.len() > 1;
    let applied = if sequential_dynamic {
        let planned = filament_group::plan_sequential(
            traversal,
            context.objects,
            context.support,
            (context.brim, context.instances),
            (
                filament_group::Input {
                    settings: &traversal.resolved.views.full,
                    raw: &traversal.project.documents().project_settings_raw,
                    plate_index: traversal.project.first_plate_id(),
                    is_bbl: context.is_bbl,
                    filaments_by_head: &[],
                    usage_types: &usage_types,
                },
                &traversal.resolved.filament_variant_checkpoint,
                geometry.clone(),
                config.clone(),
                &result.used,
            ),
        )?;
        result.scoped_orderings = planned.scoped_orderings;
        filament_group::apply(
            &mut traversal.resolved.filament_variant_checkpoint,
            filament_group::Input {
                settings: &traversal.resolved.views.full,
                raw: &traversal.project.documents().project_settings_raw,
                plate_index: traversal.project.first_plate_id(),
                is_bbl: context.is_bbl,
                // The headless producer has no usable tray records
                // (OrcaSlicer.cpp:6937–6969, FilamentGroupUtils.cpp:106–155).
                filaments_by_head: &[],
                usage_types: &usage_types,
            },
            (
                grouping_layers,
                geometry,
                config,
                Some(planned.order),
                sequential_multi_object,
            ),
        )?
    } else {
        filament_group::apply(
            &mut traversal.resolved.filament_variant_checkpoint,
            filament_group::Input {
                settings: &traversal.resolved.views.full,
                raw: &traversal.project.documents().project_settings_raw,
                plate_index: traversal.project.first_plate_id(),
                is_bbl: context.is_bbl,
                filaments_by_head: &[],
                usage_types: &usage_types,
            },
            (
                grouping_layers,
                geometry,
                config,
                None,
                sequential_multi_object,
            ),
        )?
    };
    result.nozzle_groups = Some(applied.groups);
    result.dynamic_order = applied.dynamic;
    result.published_maps = applied.published_maps;
    Ok(applied.views)
}
