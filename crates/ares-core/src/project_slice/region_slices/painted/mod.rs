//! Consumed rewrite of MultiMaterialSegmentation.cpp1955–2207.
mod apply;
mod fuzzy;
pub(in crate::project_slice) use fuzzy::apply_project as apply_fuzzy_project;
mod contour_color;
mod cut;
mod graph;
mod math;
mod merge;
mod painted_lines;
mod preprocess;
mod projection;
mod projection_visitor;
mod slabs;
mod tiles;
mod top_bottom;

use crate::project_slice::{PreparedPostRegions, centering};
use crate::{
    SliceError,
    geometry::{ClipperError, ExPolygon, union_expolygons},
};
pub(in crate::project_slice) use apply::ObjectRegions;

fn clip_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("painted geometry failed: {error:?}"))
}
fn sides(
    input: &projection::Input<'_>,
    layers: &[preprocess::Layer],
) -> Result<Vec<Vec<Vec<ExPolygon>>>, SliceError> {
    let projected = projection::project(input, layers)?;
    let mut result = Vec::with_capacity(layers.len());
    let epsilon = input.scale.scaled_delta(f64::from(0.1_f32)) as i64 as f64;
    for (layer, lines) in layers.iter().zip(projected) {
        result.push(layer_colors(input, layer, lines, epsilon)?);
    }
    Ok(result)
}

fn layer_colors(
    input: &projection::Input<'_>,
    layer: &preprocess::Layer,
    lines: Vec<painted_lines::PaintedLine>,
    epsilon: f64,
) -> Result<Vec<Vec<ExPolygon>>, SliceError> {
    let mut colors = vec![Vec::new(); input.states];
    let Some(grid) = &layer.grid else {
        return Ok(colors);
    };
    if lines.is_empty() {
        return Ok(colors);
    }
    let painted = painted_lines::post_process(grid.contours(), lines, epsilon);
    let contours = contour_color::contours(grid.contours(), &painted, input.scale);
    let ranges = island_ranges(&layer.input);
    debug_assert_eq!(ranges.last().map_or(0, |&(_, last)| last), contours.len());
    for (island, (first, last)) in layer.input.iter().zip(ranges) {
        if first == last {
            continue;
        }
        let island_poly = &contours[first..last];
        let mut regions = if contour_color::single_color(island_poly) {
            let mut regions = vec![Vec::new(); input.states];
            regions[island_poly[0][0].color].push(island.clone());
            regions
        } else {
            let local = local_island(island_poly);
            let mut regions = graph::segment(&local, input.states, input.scale)?;
            merge_small_islands(&mut regions, local.len())?;
            regions
        };
        for (color, faces) in regions.iter_mut().enumerate() {
            colors[color].append(faces);
        }
    }
    Ok(colors)
}

fn island_ranges(islands: &[ExPolygon]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::with_capacity(islands.len());
    let mut index = 0;
    for island in islands {
        let first = index;
        if !island.contour().points().is_empty() {
            index += 1;
        }
        for hole in island.holes() {
            if !hole.points().is_empty() {
                index += 1;
            }
        }
        ranges.push((first, index));
    }
    ranges
}

fn local_island(
    contours: &[Vec<painted_lines::ColoredLine>],
) -> Vec<Vec<painted_lines::ColoredLine>> {
    contours
        .iter()
        .enumerate()
        .map(|(index, lines)| {
            lines
                .iter()
                .map(|line| painted_lines::ColoredLine {
                    contour: index,
                    ..*line
                })
                .collect()
        })
        .collect()
}
// MultiMaterialSegmentation.cpp:2424-2427 merges small islands' per-colour
// faces before later booleans.
fn merge_small_islands(
    colors: &mut [Vec<ExPolygon>],
    contour_count: usize,
) -> Result<(), SliceError> {
    if contour_count > 64 {
        return Ok(());
    }
    for faces in colors {
        if faces.len() > 1 {
            *faces = union_expolygons(faces, &[]).map_err(clip_error)?;
        }
    }
    Ok(())
}
pub(in crate::project_slice) fn apply_project(
    prepared: &mut PreparedPostRegions,
    cancel: &crate::CancelToken,
) -> Result<(), SliceError> {
    let full = &prepared.resolved.views.full;
    let states = full.filament.gcode.filament_diameter.0.len() + 1;
    let extruders = full.filament.gcode.filament_diameter.0.len();
    let nozzle = full.project.print.nozzle_diameter.0[0].0;
    for (object, metadata) in prepared.objects.iter_mut().zip(&prepared.painting) {
        if !metadata.active {
            continue;
        }
        let resolved = prepared
            .resolved
            .objects
            .iter()
            .find(|resolved| resolved.source_object_index == object.plan.source_object_index)
            .unwrap();
        let source = &prepared.project.objects()[resolved.source_object_index];
        let planes = object
            .plan
            .layers
            .iter()
            .map(|layer| layer.slice_z)
            .collect::<Vec<_>>();
        let heights = object
            .plan
            .layers
            .iter()
            .map(|layer| layer.height as f32)
            .collect::<Vec<_>>();
        let group = &resolved.print_objects[object.plan.transform_index];
        let (transform, center) = centering::sliced_frame(
            source,
            group,
            object.plan.belt_slice.as_ref(),
            prepared.scale,
        )?;
        let input = projection::Input {
            painting: projection::Painting::Mmu,
            cancel,
            source,
            transform,
            center,
            planes: &planes,
            states,
            scale: prepared.scale,
        };
        let layers = preprocess::prepare(object, prepared.scale).map_err(clip_error)?;
        let mut side = sides(&input, &layers)?;
        // MMS2199–2201 casts option doubles before2169–2170 scales the float millimeters.
        let width = resolved.object.mmu_segmented_region_max_width.0 as f32;
        let depth = resolved.object.mmu_segmented_region_interlocking_depth.0 as f32;
        if (width > 0.0 || depth > 0.0) && !resolved.object.interlocking_beam.0 {
            cut::cut_segmented_layers(
                &layers,
                &mut side,
                prepared.scale.scaled_delta(f64::from(width)) as f32,
                prepared.scale.scaled_delta(f64::from(depth)) as f32,
            )
            .map_err(clip_error)?;
        }
        let caps = top_bottom::segment(
            &input,
            &layers,
            (&object.regions, &prepared.resolved.views.full),
            &heights,
            (nozzle, resolved.object.line_width),
        )?;
        let segmentation = merge::merge(side, caps, &layers, prepared.scale).map_err(clip_error)?;
        apply::apply(object, metadata, segmentation, extruders, prepared.scale)?;
    }
    Ok(())
}
