//! Chunk-wide object slices and spacing (`AvoidCrossingPerimeters.cpp:511-529`).

use super::schedule::LayerToPrint;
use crate::{
    geometry::ExPolygon,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

/// The source's leading object layer, otherwise support layer
/// (`GCode.cpp:4559–4591,4664`), installed before per-tool traversal.
pub(super) fn on_first_layer(
    traversal: &PreparedPostClassicTraversal,
    entries: &[LayerToPrint],
    support: &[Vec<crate::project_slice::support_material::InstalledSupportLayer>],
) -> bool {
    let entry = entries
        .iter()
        .find(|entry| entry.object_layer.is_some())
        .or_else(|| entries.iter().find(|entry| entry.support_layer.is_some()))
        .expect("printing chunk has an object or support layer");
    if let Some(index) = entry.object_layer {
        let layer = &traversal.objects[entry.object_index].physical_layers()[index];
        layer.id == 0 && (layer.print_z - layer.height).abs() < 1e-4
    } else {
        let index = entry
            .support_layer
            .expect("support entry retains layer index");
        let layer = &support[entry.object_index][index];
        layer.id == 0 && (layer.print_z - layer.height).abs() < 1e-4
    }
}

/// `collect_layers_to_print` indexes the group by object, and `process_layer`
/// takes the first physical object layer (otherwise support), not the group Z
/// used for ordering (`GCode.cpp:2533–2547,6611–6645,6732`).
pub(super) fn leading_print_z(
    traversal: &PreparedPostClassicTraversal,
    entries: &[LayerToPrint],
    support: &[Vec<crate::project_slice::support_material::InstalledSupportLayer>],
) -> Option<f64> {
    let entry = entries
        .iter()
        .filter(|entry| entry.object_layer.is_some() || entry.support_layer.is_some())
        .min_by_key(|entry| (entry.object_layer.is_none(), entry.object_index))?;
    if let Some(layer) = entry.object_layer {
        Some(traversal.objects[entry.object_index].physical_layers()[layer].print_z)
    } else {
        entry
            .support_layer
            .map(|layer| support[entry.object_index][layer].print_z)
    }
}

// The by-layer `LayerResult` compares the physical object layer ID against
// `layers_to_print.size() - 1` (`GCode.cpp:5196–5198,5292–5294,6638`).
// Belt layer IDs can be offset from the index of the last printable chunk.
pub(super) fn spiral_last_layer(
    traversal: &PreparedPostClassicTraversal,
    entries: &[LayerToPrint],
    layer_count: usize,
) -> bool {
    entries.iter().any(|entry| {
        entry.object_layer.is_some_and(|layer| {
            traversal.objects[entry.object_index].physical_layers()[layer].id
                == layer_count.saturating_sub(1)
        })
    })
}

fn layer_at_z(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    print_z: f64,
) -> Option<usize> {
    let layers = traversal.objects[object_index].physical_layers();
    let idx = layers.partition_point(|layer| layer.print_z < print_z - 1.0e-4);
    (idx < layers.len() && (layers[idx].print_z - print_z).abs() <= 1.0e-4).then_some(idx)
}

fn layer_below_z(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    print_z: f64,
) -> Option<usize> {
    let layers = traversal.objects[object_index].physical_layers();
    layers
        .partition_point(|layer| layer.print_z < print_z + 1.0e-4)
        .checked_sub(1)
}

fn layers_at_print_z(
    traversal: &PreparedPostClassicTraversal,
    print_z: f64,
) -> Vec<(usize, usize, &[ExPolygon])> {
    let mut out = Vec::new();
    for object_index in 0..traversal.objects.len() {
        if let Some(index) = layer_at_z(traversal, object_index, print_z)
            && let Some(slices) = traversal.objects[object_index].slices(index)
        {
            out.push((object_index, index, slices));
        }
    }
    out
}

pub(super) fn spacing(
    traversal: &PreparedPostClassicTraversal,
    print_z: f64,
    fallback_object: usize,
) -> f64 {
    let mut spacing = 0.0_f32;
    let mut count = 0usize;
    for (object_index, index, _) in layers_at_print_z(traversal, print_z) {
        let object = &traversal.objects[object_index];
        let (sum, regions) = object.perimeter_spacing_sum_count(index, traversal.scale);
        spacing += sum;
        count += regions;
    }
    if count > 0 {
        f64::from(spacing / count as f32)
    } else {
        f64::from(default_perimeter_spacing_scaled(traversal, fallback_object))
    }
}

/// `get_default_perimeter_spacing` (`AvoidCrossingPerimeters.cpp:479-488`):
/// scaled nozzle-diameter average over this object's used extruders.
pub(super) fn default_perimeter_spacing_scaled(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
) -> f32 {
    let owner = &traversal.objects[object_index];
    let (source_object_index, _) = owner
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object
        .identity();
    let resolved = traversal
        .resolved
        .objects
        .iter()
        .find(|object| object.source_object_index == source_object_index)
        .expect("traversal object retains its resolved source");
    let source = &traversal.project.objects()[source_object_index];
    let has_brim = traversal.resolved.objects.iter().any(|object| {
        crate::project::effective_config::usage::has_brim(
            &object.object,
            traversal.project.objects()[object.source_object_index].has_brim_points(),
        )
    });
    let mut extruders = Vec::with_capacity(resolved.all_regions.len() * 3 + source.volumes().len());
    for region in &resolved.all_regions {
        crate::project::effective_config::usage::append_region_filaments(
            &mut extruders,
            region,
            has_brim,
        );
    }
    for volume in source.volumes().iter().filter(|volume| {
        volume.precise_seam().is_none()
            && matches!(
                volume.volume_type(),
                crate::ProjectVolumeType::ModelPart | crate::ProjectVolumeType::ParameterModifier
            )
    }) {
        let selector = match volume.region_overrides().extruder {
            Some(selector) if selector.0 != 0 => selector.0,
            _ => source
                .region_overrides()
                .extruder
                .map_or(1, |value| value.0),
        };
        if selector > 0 {
            extruders.push(selector as usize - 1);
        }
    }
    extruders.sort_unstable();
    extruders.dedup();
    let nozzles = &traversal
        .resolved
        .views
        .full
        .project
        .print
        .nozzle_diameter
        .0;
    let total = extruders
        .iter()
        .map(|&index| {
            let diameter = nozzles.get(index).unwrap_or(&nozzles[0]).0;
            (diameter / traversal.scale.factor()) as f32
        })
        .sum::<f32>();
    total / extruders.len() as f32
}
pub(super) fn boundary_slices(
    traversal: &PreparedPostClassicTraversal,
    entries: &[LayerToPrint],
    instances: &[Vec<super::Instance>],
    print_z: f64,
) -> Vec<ExPolygon> {
    let mut slices = Vec::new();
    let mut push_object = |object_index: usize, layer_slices: &[ExPolygon]| {
        for instance in &instances[object_index] {
            let dx = instance.shift.x();
            let dy = instance.shift.y();
            let translate = |polygon: crate::geometry::Polygon| {
                crate::geometry::Polygon::new(
                    polygon
                        .points()
                        .iter()
                        .map(|point| crate::geometry::Point::new(point.x() + dx, point.y() + dy))
                        .collect(),
                )
            };
            slices.extend(layer_slices.iter().map(|expolygon| {
                let (contour, holes) = expolygon.clone().into_parts();
                ExPolygon::new(
                    translate(contour),
                    holes.into_iter().map(translate).collect(),
                )
            }));
        }
    };
    for (object_index, _, layer_slices) in layers_at_print_z(traversal, print_z) {
        push_object(object_index, layer_slices);
    }
    let support_only = entries.iter().all(|entry| entry.object_layer.is_none())
        && entries.iter().any(|entry| entry.support_layer.is_some());
    if support_only {
        for object_index in 0..traversal.objects.len() {
            if let Some(index) = layer_below_z(traversal, object_index, print_z)
                && let Some(layer_slices) = traversal.objects[object_index].slices(index)
            {
                push_object(object_index, layer_slices);
            }
        }
    }
    slices
}

pub(super) fn origin_boundary(
    traversal: &PreparedPostClassicTraversal,
    entries: &[LayerToPrint],
    slices: &std::rc::Rc<[ExPolygon]>,
    chunk_spacing: f64,
) -> super::super::motion::OriginBoundary {
    let layer_spacing = entries
        .iter()
        .find_map(|entry| {
            entry.object_layer.and_then(|index| {
                traversal.objects[entry.object_index].perimeter_spacing(index, traversal.scale)
            })
        })
        .unwrap_or_else(|| {
            default_perimeter_spacing_scaled(
                traversal,
                entries.first().map_or(0, |entry| entry.object_index),
            )
        });
    super::super::motion::OriginBoundary {
        slices: std::rc::Rc::clone(slices),
        chunk_spacing,
        router_spacing: layer_spacing,
        scale: traversal.scale,
    }
}
