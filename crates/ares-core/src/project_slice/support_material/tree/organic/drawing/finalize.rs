//! Final `organic_draw_branches` outward smoothing, subtraction and allocation.

use super::super::interface_placer::{GeneratorLayer, LayerType, RoofLayers, layer_z};
use super::{Slice, geometry_error};
use crate::{
    CancelToken, SliceError,
    geometry::{
        Polygon, difference_polygons_paths, mutable_polygon::smooth_outward,
        simplification::polygons_simplify, union_polygons_paths,
    },
};

pub(in super::super) fn allocate_layers(
    slices: Vec<Slice>,
    graph_layers: usize,
    roofs: &mut RoofLayers,
    layer_context: &super::OrganicLayerContext<'_>,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    let config = layer_context.config;
    let scale = layer_context.scale;
    let top_contacts = &roofs.top_contacts;
    let intermediate_layers = &roofs.intermediate_layers;
    let storage = &roofs.storage;
    let items = slices
        .into_iter()
        .take(graph_layers)
        .enumerate()
        .collect::<Vec<_>>();
    let prepared = crate::parallel::par_map_try(items, cancel, |(layer, slice)| {
        debug_assert!(intermediate_layers[layer].is_none());
        let mut base = if slice.polygons.is_empty() {
            Vec::new()
        } else if slice.num_branches > 1 {
            union_polygons_paths(&slice.polygons).map_err(geometry_error)?
        } else {
            slice.polygons
        };
        let mut bottom = if slice.bottom_contacts.is_empty() {
            Vec::new()
        } else if slice.num_branches > 1 {
            union_polygons_paths(&slice.bottom_contacts).map_err(geometry_error)?
        } else {
            slice.bottom_contacts
        };
        if !base.is_empty() {
            base = smooth_outward(
                union_polygons_paths(&base).map_err(geometry_error)?,
                config.mesh.support_line_width,
                scale,
            );
            base = polygons_simplify(
                base,
                scale.scaled_delta(0.03).min(config.mesh.resolution as f64),
            )
            .map_err(geometry_error)?;
        }
        if let Some(top) = top_contacts[layer]
            && !storage[top].polygons.is_empty()
            && !base.is_empty()
        {
            base =
                difference_polygons_paths(&base, &storage[top].polygons).map_err(geometry_error)?;
            if !bottom.is_empty() {
                bottom = difference_polygons_paths(&bottom, &storage[top].polygons)
                    .map_err(geometry_error)?;
            }
        }
        if !bottom.is_empty() {
            base = difference_polygons_paths(&base, &bottom).map_err(geometry_error)?;
        }
        if !base.is_empty() {
            base = union_polygons_paths(&base).map_err(geometry_error)?;
        }
        Ok((layer, bottom, base))
    })?;
    for (layer, bottom, base) in prepared {
        if !bottom.is_empty() {
            let index = allocate(
                roofs,
                LayerType::BottomContact,
                bottom,
                layer,
                layer_context,
            );
            roofs.bottom_contacts[layer] = Some(index);
        }
        if !base.is_empty() {
            let index = allocate(roofs, LayerType::Base, base, layer, layer_context);
            roofs.intermediate_layers[layer] = Some(index);
        }
    }
    Ok(())
}

fn allocate(
    roofs: &mut RoofLayers,
    kind: LayerType,
    polygons: Vec<Polygon>,
    layer: usize,
    layer_context: &super::OrganicLayerContext<'_>,
) -> usize {
    let config = layer_context.config;
    let slicing = layer_context.slicing;
    let print_z = layer_z(slicing, config, layer);
    let bottom_z = if layer > 0 {
        layer_z(slicing, config, layer - 1)
    } else {
        0.0
    };
    let index = roofs.storage.len();
    roofs.storage.push(GeneratorLayer {
        kind,
        print_z,
        bottom_z,
        height: print_z - bottom_z,
        polygons,
    });
    index
}
