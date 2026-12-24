//! Chunk-wide object slices and spacing (`AvoidCrossingPerimeters.cpp:511-529`).

use super::schedule::LayerToPrint;
use crate::{
    geometry::ExPolygon,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

/// The source's leading object layer, otherwise support/raft layer
/// (`GCode.cpp:4559–4591,4664`), installed before per-tool traversal.
pub(super) fn on_first_layer(
    traversal: &PreparedPostClassicTraversal,
    entries: &[LayerToPrint],
    support: &[Vec<crate::project_slice::support_material::InstalledSupportLayer>],
    raft: &Option<super::RaftSchedule>,
) -> bool {
    let entry = entries
        .iter()
        .find(|entry| entry.object_layer.is_some())
        .or_else(|| entries.iter().find(|entry| entry.support_layer.is_some()))
        .unwrap_or(&entries[0]);
    if let Some(index) = entry.object_layer {
        let layer = &traversal.objects[entry.object_index].physical_layers()[index];
        layer.id == 0 && (layer.print_z - layer.height).abs() < 1e-4
    } else if let Some(index) = entry.support_layer {
        let layer = &support[entry.object_index][index];
        layer.id == 0 && (layer.print_z - layer.height).abs() < 1e-4
    } else {
        let index = entry.raft_layer.expect("raft entry retains layer index");
        let layer =
            &raft.as_ref().expect("raft entry retains schedule").plans[entry.object_index][index];
        index == 0 && layer.z.bottom_z.abs() < 1e-4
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

fn layers_at_print_z<'a>(
    traversal: &'a PreparedPostClassicTraversal,
    print_z: f64,
) -> Vec<(usize, usize, &'a [ExPolygon])> {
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

pub(super) fn spacing(traversal: &PreparedPostClassicTraversal, print_z: f64) -> f64 {
    let mut spacing = 0.0f32;
    let mut count = 0usize;
    for (object_index, index, layer_slices) in layers_at_print_z(traversal, print_z) {
        let object = &traversal.objects[object_index];
        let (sum, regions) = object.perimeter_spacing_sum_count(index);
        spacing += sum as f32;
        count += regions;
    }
    let spacing = if count > 0 {
        f64::from(spacing / count as f32)
    } else {
        let diameters = &traversal
            .resolved
            .views
            .full
            .project
            .print
            .nozzle_diameter
            .0;
        diameters.iter().map(|d| d.0).sum::<f64>() / diameters.len().max(1) as f64
    };
    spacing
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
            entry.object_layer.map(|index| {
                traversal.objects[entry.object_index]
                    .perimeter_spacing(index)
                    .unwrap_or_default()
            })
        })
        .unwrap_or_default();
    super::super::motion::OriginBoundary {
        slices: std::rc::Rc::clone(slices),
        chunk_spacing,
        router_spacing: traversal
            .scale
            .checked_scale(f64::from(layer_spacing))
            .map_or(0.0, |spacing| spacing as f32),
        scale: traversal.scale,
    }
}
