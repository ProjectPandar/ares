//! ToolOrdering.cpp:445-476,1278-1316: actual layer usage precedes grouping and reorder,
//! with a second grouping + reorder pass when `insert_wipe_tower_extruder` adds a tool.
use super::{
    LayerTools, OrderingScope, ToolOrdering, apply_reorder, collect_layers, finalize_ordering,
    max_layer_height, partitions,
};
use crate::SliceError;
use crate::project_slice::gcode_emit::layers::Instance;
use crate::project_slice::gcode_emit::wipe_tower::estimate::config::DynamicPrintConfig;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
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

pub(in crate::project_slice::gcode_emit) fn build_recommended(
    horizontal: &mut PreparedPostHorizontalShellPropagation,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    (brim, instances): (&[Option<BeltBrimPlan>], &[Vec<Instance>]),
) -> Result<(ToolOrdering, Vec<ToolOrdering>), SliceError> {
    let collected = collect_layers(
        &horizontal.predecessor,
        objects,
        support,
        brim,
        OrderingScope::All,
    )?;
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
    let context = group_pass::Context {
        objects,
        support,
        brim,
        instances,
        is_bbl,
        multiple_nozzles,
    };
    let mut layers = collected.layers;
    let mut pass = group_pass::run(horizontal, &layers, &context, false)?;
    apply_reorder(
        &mut layers,
        &horizontal.predecessor,
        (false, false),
        pass.dynamic_for_global(),
    )?;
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
        pass = group_pass::run(horizontal, &layers, &context, true)?;
        apply_reorder(
            &mut layers,
            &horizontal.predecessor,
            (false, false),
            pass.dynamic_for_global(),
        )?;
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
    let mut ordering = finalize_ordering(traversal, layers, collected.used_mixed_filaments);
    let mut nozzle_groups = pass.nozzle_groups;
    let mut assignments_published = pass.assignments_published;
    if let Some(group) = pass.manual_group {
        // Print.cpp:3705–3743 also publishes the print-wide result when
        // sequential manual printing skips write-back.
        nozzle_groups = Some(group.groups);
        traversal.resolved.published_maps = Some(group.maps.clone());
        traversal.resolved.manual_nozzle_maps = Some(group.maps);
        assignments_published = true;
    }
    if let Some(groups) = nozzle_groups {
        ordering.nozzle_groups = groups;
    }
    ordering.layered_group = pass.dynamic_order.map(|order| order.layered);
    traversal.resolved.process_nozzle_assignments = assignments_published.then(|| {
        let nozzle_map = traversal
            .resolved
            .published_maps
            .as_ref()
            .or(traversal.resolved.manual_nozzle_maps.as_ref())
            .map_or(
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
    ordering.grouped_filaments = pass.used;
    Ok((ordering, pass.scoped_orderings))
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
    )?;
    let geometry =
        geometric_unprintables(&horizontal.objects, traversal, context.objects, &config)?;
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

// Print.cpp:3670–3696 collects the layer tools of each instance in model order.
fn sequential_filament_layers(
    traversal: &PreparedPostClassicTraversal,
    objects: &[Vec<OrderedExtrusionLayer>],
    support: &[Vec<InstalledSupportLayer>],
    instances: &[Vec<Instance>],
) -> Result<Vec<LayerTools>, SliceError> {
    let mut layers = Vec::new();
    for (object, copies) in instances.iter().enumerate() {
        let object_layers = collect_layers(
            traversal,
            objects,
            support,
            &[],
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
