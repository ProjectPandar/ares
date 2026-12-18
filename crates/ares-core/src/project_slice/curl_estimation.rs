//! Source-owned curled-perimeter estimation stage
//! (`PrintObject::estimate_curled_extrusions`, `PrintObject.cpp:897-913`
//! → `SupportSpotsGenerator::estimate_malformations`,
//! `SupportSpotsGenerator.cpp:141-196`).
//!
//! Runs once per object over the ORIGINAL ordered perimeters — before
//! `simplify_extrusion_path` (`Print.cpp:2303/2393` before `:2571`) and
//! before seam placement (`GCode.cpp:5752-5775` copies and splits the
//! loop only at emit). Each external entity's concatenated sub-path
//! points (`collect_points`) are estimated with the region's nominal
//! `frExternalPerimeter` flow width (`get_flow_width`,
//! `SupportSpotsGenerator.cpp:92`) — not the emitted path width — and
//! the results become the per-layer `Layer::curled_lines` the overhang
//! estimator consumes one layer later.

use crate::{
    CancelToken, OrcaFloats, SliceError,
    geometry::{CoordinateScale, LineDistanceTree},
    project_slice::{
        gcode_emit::motion::{CurlEstimate, CurledLine, ExternalEntityPoints, estimate_object},
        island_print_order::{
            IslandPrintEntity, OrderedExtrusionLayer, PreparedPostIslandPrintOrder,
        },
        perimeters::{
            classic::{
                entity_collections::ExtrusionEntity,
                materialize::{ExtrusionPath, ExtrusionRole},
            },
            flow::resolve_nominal_external_perimeter_flow,
            types::RegionLayerIndex,
        },
    },
};

mod plugin;
pub(super) use plugin::observe;
pub use plugin::{CurledExtrusions, CurledLayer};

/// One entry per object: each physical layer's `Layer::curled_lines`.
pub(in crate::project_slice) fn estimate(
    prepared: &PreparedPostIslandPrintOrder,
    cancel: &CancelToken,
) -> Result<Vec<Vec<Vec<CurledLine>>>, SliceError> {
    let traversal = &prepared
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let scale = traversal.scale;
    let nozzle_diameters = &traversal.resolved.views.full.project.print.nozzle_diameter;
    let ordered_objects = &prepared.objects;
    crate::parallel::par_range_map_ordered_try(ordered_objects.len(), cancel, |object_index| {
        let layers = &ordered_objects[object_index];
        // `PrintObject.cpp:899-901`: any print region enabling overhang
        // speed runs the estimation for the whole object.
        let resolved = traversal.print_object_config(object_index).0;
        if !resolved
            .all_regions
            .iter()
            .any(|region| region.enable_overhang_speed.any_enabled())
        {
            return Ok(Vec::new());
        }
        let object = &traversal.objects[object_index];
        let input = &object
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let heights = object.physical_layers();
        let widths = resolve_region_widths(input, &resolved.object, nozzle_diameters, layers)?;
        let lower_lines =
            crate::parallel::par_range_map_try(layers.len(), cancel, |layer_index| {
                Ok(object.lower_slices(layer_index).map(|slices| {
                    slices
                        .iter()
                        .flat_map(crate::geometry::ExPolygon::lines)
                        .collect::<Vec<_>>()
                }))
            })?;
        let built = crate::parallel::par_range_map_try(layers.len(), cancel, |layer_index| {
            let boundary = lower_lines[layer_index]
                .as_ref()
                .map(|lines| LineDistanceTree::new(lines));
            let entities = external_entities(&layers[layer_index], &widths, scale);
            Ok((boundary, entities))
        })?;
        let (boundaries, entity_lists): (Vec<_>, Vec<_>) = built.into_iter().unzip();
        let estimated: Vec<_> = entity_lists
            .into_iter()
            .enumerate()
            .map(|(layer_index, entities)| CurlEstimate {
                entities,
                height: heights[layer_index].height as f32,
                lower_boundary: boundaries[layer_index].as_ref(),
            })
            .collect();
        Ok(estimate_object(scale, &estimated))
    })
}

fn resolve_region_widths(
    input: &crate::project_slice::perimeters::types::PostPerimeterInputPrintObject,
    object: &crate::ObjectOptions,
    nozzle_diameters: &OrcaFloats,
    layers: &[OrderedExtrusionLayer],
) -> Result<Vec<Option<f32>>, SliceError> {
    let mut widths = Vec::new();
    let region_layers = layers.iter().enumerate().flat_map(|(layer_index, layer)| {
        layer.islands.iter().flat_map(move |island| {
            island
                .perimeter_regions
                .iter()
                .map(move |&r| (r, layer_index))
        })
    });
    for (region_index, layer_index) in region_layers {
        ensure_region_width(
            &mut widths,
            (region_index, layer_index),
            input,
            object,
            nozzle_diameters,
        )?;
    }
    Ok(widths)
}

fn ensure_region_width(
    widths: &mut Vec<Option<f32>>,
    (region_index, layer_index): (usize, usize),
    input: &crate::project_slice::perimeters::types::PostPerimeterInputPrintObject,
    object: &crate::ObjectOptions,
    nozzle_diameters: &OrcaFloats,
) -> Result<(), SliceError> {
    if widths.get(region_index).and_then(|&w| w).is_some() {
        return Ok(());
    }
    let record = input.records[input.region_layer_record_index(RegionLayerIndex {
        region_index,
        layer_index,
    })]
    .as_ref()
    .expect("a printed perimeter region has an input record");
    let width = resolve_nominal_external_perimeter_flow(
        object,
        input.region_options(record),
        nozzle_diameters,
    )?
    .width;
    if widths.len() <= region_index {
        widths.resize(region_index + 1, None);
    }
    widths[region_index] = Some(width);
    Ok(())
}

/// The entity's concatenated sub-path polylines when it is an external
/// perimeter (`collect_points`, `ExtrusionEntity.hpp:507-512,431-435`;
/// role = first path's role, `ExtrusionEntity.hpp:415`).
fn external_paths(item: &ExtrusionEntity) -> Option<&[ExtrusionPath]> {
    let paths = match item {
        ExtrusionEntity::Loop(ordered) => &ordered.extrusion_loop.paths,
        ExtrusionEntity::MultiPath(multi_path) => &multi_path.paths,
        ExtrusionEntity::Path(path) => std::slice::from_ref(path),
    };
    paths
        .first()
        .is_some_and(|path| path.role == ExtrusionRole::ExternalPerimeter)
        .then_some(paths)
}

/// The layer's external-perimeter entities in collected order — each
/// island's perimeter collections flattened per entity
/// (`layer_region->perimeters.flatten()`) with the owning region's
/// nominal `frExternalPerimeter` flow width.
fn external_entities(
    layer: &OrderedExtrusionLayer,
    widths: &[Option<f32>],
    scale: CoordinateScale,
) -> Vec<ExternalEntityPoints> {
    let mut collections = Vec::new();
    for island in &layer.islands {
        let mut regions = island.perimeter_regions.iter();
        for entity in &island.entities {
            if let IslandPrintEntity::Perimeter(collection) = entity {
                let &region_index = regions.next().expect("perimeter retains its source region");
                collections.push((collection, region_index));
            }
        }
    }
    // SupportSpotsGenerator.cpp:146–176 visits region perimeters before island grouping.
    collections.sort_unstable_by_key(|(collection, _)| collection.source_order);
    let mut entities = Vec::new();
    for (collection, region_index) in collections {
        let width = widths[region_index].expect("resolved nominal region width");
        push_entity_points(&collection.entities, width, scale, &mut entities);
    }
    entities
}

/// Each external entity's concatenated points with its region's nominal
/// width (`collect_points`, `ExtrusionEntity.hpp:507-512,431-435`).
fn push_entity_points(
    items: &[ExtrusionEntity],
    width: f32,
    scale: CoordinateScale,
    entities: &mut Vec<ExternalEntityPoints>,
) {
    for item in items {
        let Some(paths) = external_paths(item) else {
            continue;
        };
        entities.push((
            paths
                .iter()
                .flat_map(|path| path.polyline.points.iter())
                .map(|point| (scale.unscale(point.x), scale.unscale(point.y)))
                .collect::<Vec<_>>(),
            width,
        ));
    }
}
