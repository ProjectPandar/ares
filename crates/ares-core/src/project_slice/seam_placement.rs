mod alignment;
pub(in crate::project_slice) mod fitting;
pub(in crate::project_slice) mod kdtree;
mod mesh;
pub(super) mod paint;
mod placement;
pub(super) mod precise_seam;
mod runtime;
mod sampling;
mod short_edge_collapse;
mod spatial;
mod spline;
mod split;
mod visibility;

use std::{collections::BTreeMap, rc::Rc};

use crate::{
    CancelToken, ProcessSeamPosition, SliceError,
    project_slice::{
        island_print_order::{
            NearestSeamLayer, OrderedExtrusionLayer, PreparedPostIslandPrintOrder,
        },
        perimeters::classic::traversal::PreparedPostClassicTraversal,
        seam_candidates::SeamCandidate,
    },
};

const VISIBILITY_SAMPLE_COUNT: usize = 30_000;
const ANGLE_IMPORTANCE_ALIGNED: f32 = 0.6;
/// `SeamPlacer.hpp:126` — angle weight for the spNearest comparator.
const ANGLE_IMPORTANCE_NEAREST: f32 = 1.0;

/// `SeamPlacer.cpp:44-49` — `gauss(value, mean, falloff)` used for the
/// emit-time distance penalty (`cpp:784-785`).
fn gauss_penalty(value: f32, falloff_speed: f32) -> f32 {
    let denominator = falloff_speed * value * value + 1.0;
    let exponent = 1.0 / denominator;
    let exponential = crate::scalar_math::expf::exp(exponent);
    let normalization = crate::scalar_math::expf::exp(1.0);
    (exponential - 1.0) / (normalization - 1.0)
}

pub(in crate::project_slice) use runtime::{
    place_nearest, place_nearest_penalized, place_nearest_projection,
};

pub(in crate::project_slice) fn apply(
    prepared: &mut PreparedPostIslandPrintOrder,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    let predecessor = &prepared.predecessor;
    let traversal = &predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let configurations = (0..traversal.objects.len())
        .map(|index| traversal.print_object_config(index).0)
        .collect::<Vec<_>>();
    let placements = runtime::placement_modes(
        &configurations,
        traversal.resolved.views.full.process.print.spiral_mode.0,
    );
    if !placements.iter().any(Option::is_some) {
        return Ok(());
    }

    // `SeamPlacer.cpp::compute_global_occlusion` uses each PrintObject's
    // `trafo_sliced`, including its belt rotation and lift.
    let mut visibilities = Vec::with_capacity(placements.len());
    let mut visibility_cache = BTreeMap::new();
    for (object_index, placement) in placements.iter().enumerate() {
        cancel.check()?;
        // SeamPlacer.cpp:2149–2167 leaves rear/random visibility at zero.
        if !matches!(
            placement,
            Some(
                ProcessSeamPosition::Aligned
                    | ProcessSeamPosition::Nearest
                    | ProcessSeamPosition::AlignedBack
            )
        ) {
            visibilities.push(None);
            continue;
        }
        let (source, group) = traversal.print_object_config(object_index);
        let front_bias =
            placement.is_some_and(|mode| mode == crate::ProcessSeamPosition::AlignedBack);
        // Print.cpp:3136-3157 shares toolpaths across equal geometry and
        // transforms, while SeamPlacer.cpp:2151 recomputes the global
        // occlusion field per PrintObject; it depends only on that mesh and
        // the front bias.
        let key = (group.representative, front_bias);
        if let Some(visibility) = visibility_cache.get(&key) {
            visibilities.push(Some(Rc::clone(visibility)));
            continue;
        }
        let object = &traversal.project.objects()[source.source_object_index];
        let transform = traversal.objects[object_index]
            .belt_slice_transform()
            .unwrap_or_else(|| mesh::centered_transform(object, group, traversal.scale));
        let mesh = mesh::TriangleMesh::from_object(object, transform);
        if mesh.triangles.is_empty() {
            visibilities.push(None);
        } else {
            let visibility = Rc::new(visibility::GlobalVisibility::from_mesh(
                mesh,
                VISIBILITY_SAMPLE_COUNT,
                front_bias,
                cancel,
            )?);
            visibilities.push(Some(Rc::clone(&visibility)));
            visibility_cache.insert(key, visibility);
        }
    }
    let nozzle_diameter = traversal
        .resolved
        .views
        .full
        .project
        .print
        .nozzle_diameter
        .0
        .first()
        .map_or(0.4, |value| value.0) as f32;
    let mut nearest_seam_plans = std::mem::take(&mut prepared.nearest_seam_plans);
    nearest_seam_plans.resize_with(placements.len(), Vec::new);
    apply_objects(
        &mut prepared.objects,
        traversal,
        SeamObjectSettings {
            placements: &placements,
            visibilities: &visibilities,
            nozzle_diameter,
            cancel,
        },
        &mut nearest_seam_plans,
    )?;
    prepared.nearest_seam_plans = nearest_seam_plans;
    Ok(())
}

/// Inputs from `SeamPlacer.cpp::SeamPlacer::init object choices and visibility`.
struct SeamObjectSettings<'a> {
    placements: &'a [Option<ProcessSeamPosition>],
    visibilities: &'a [Option<Rc<visibility::GlobalVisibility>>],
    nozzle_diameter: f32,
    cancel: &'a CancelToken,
}

fn apply_objects(
    objects: &mut [Vec<OrderedExtrusionLayer>],
    traversal: &PreparedPostClassicTraversal,
    SeamObjectSettings {
        placements,
        visibilities,
        nozzle_diameter,
        cancel,
    }: SeamObjectSettings<'_>,
    nearest_plans: &mut [Vec<NearestSeamLayer>],
) -> Result<(), SliceError> {
    for (object_index, layers) in objects.iter_mut().enumerate() {
        cancel.check()?;
        let Some(placement) = placements[object_index] else {
            continue;
        };
        let visibility = visibilities[object_index].as_deref();
        if visibility.is_none()
            && !matches!(
                placement,
                ProcessSeamPosition::Back | ProcessSeamPosition::Random
            )
        {
            continue;
        }
        // SeamPlacer.cpp:1024-1032 consumes each physical Layer::slice_z.
        let layer_zs = traversal.objects[object_index]
            .physical_layers()
            .iter()
            .map(|layer| layer.slice_z as f32)
            .collect::<Vec<_>>();
        let (source, group) = traversal.print_object_config(object_index);
        let paint = paint::SeamPaint::from_object(
            &traversal.project.objects()[source.source_object_index],
            group,
            traversal.scale,
        )?;
        // Precise seam modifier slices (`SeamPlacer.cpp:2138-2141`): sliced
        // once per object in the same centered frame as the occlusion mesh
        // above (belt transforms included, so precise helpers slice in
        // the belt frame on belt printers).
        let precise_transform = traversal.objects[object_index]
            .belt_slice_transform()
            .unwrap_or_else(|| {
                mesh::centered_transform(
                    &traversal.project.objects()[source.source_object_index],
                    group,
                    traversal.scale,
                )
            });
        let (precise_slices, weak_slices) = precise_seam::modifier_slices(
            &traversal.project.objects()[source.source_object_index],
            precise_transform,
            traversal.scale,
            &layer_zs,
            cancel,
        )?;
        let mut plans = alignment::prepare(
            (layers, &layer_zs),
            traversal,
            object_index,
            nozzle_diameter,
            alignment::PreparationInput {
                visibility,
                paint: paint.as_ref(),
                precise: &precise_slices,
                weak: &weak_slices,
                cancel,
            },
        )?;
        match placement {
            ProcessSeamPosition::Aligned
            | ProcessSeamPosition::AlignedBack
            | ProcessSeamPosition::Back => {
                cancel.check()?;
                alignment::align(&mut plans);
                cancel.check()?;
            }
            ProcessSeamPosition::Random => alignment::randomize(&mut plans, cancel)?,
            ProcessSeamPosition::Nearest => {
                // `SeamPlacer.cpp:1465` skips `pick_seam_point` for spNearest —
                // the seam is picked at emit with actual nozzle position
                // (`place_seam` cpp:1500-1560 via
                // `pick_nearest_seam_point_index` cpp:930-940). Store the
                // penalty data for the emit-time selection; no loop splitting
                // here.
                nearest_plans[object_index] = nearest_seam_data(&plans, visibility.unwrap());
                continue;
            }
        }
        restore_precise_seam(&mut plans);
        let staggered = traversal
            .print_object_config(object_index)
            .0
            .object
            .staggered_inner_seams
            .0;
        for (layer, plan) in layers.iter_mut().zip(&plans) {
            cancel.check()?;
            placement::place_layer(layer, plan, staggered, traversal.scale);
        }
    }
    Ok(())
}

/// `PreciseSeam::restore_precise_seam_positions`
/// (`SeamPlacer.cpp:2206-2208`, `PreciseSeam.cpp:1039-1058`): after
/// alignment/random choices are final, perimeters with a strong precise
/// point take that seam index and final position back.
fn restore_precise_seam(plans: &mut [alignment::LayerPlan]) {
    for plan in plans.iter_mut() {
        if plan.choices.len() != plan.candidates.perimeters.len() {
            continue;
        }
        for (perimeter, choice) in plan
            .candidates
            .perimeters
            .iter()
            .zip(plan.choices.iter_mut())
        {
            if let Some(precise) = perimeter.precise_seam {
                choice.seam_index = precise.index;
                choice.final_position = Some(mesh::Vec3::new(
                    precise.position.x,
                    precise.position.y,
                    precise.position.z,
                ));
            }
        }
    }
}

fn nearest_seam_data(
    plans: &[alignment::LayerPlan],
    visibility: &visibility::GlobalVisibility,
) -> Vec<NearestSeamLayer> {
    plans
        .iter()
        .map(|plan| {
            let scores = plan
                .candidates
                .points
                .iter()
                .map(|candidate| {
                    let position = mesh::Vec3::new(
                        candidate.position.x,
                        candidate.position.y,
                        candidate.position.z,
                    );
                    visibility.at(position)
                        + ANGLE_IMPORTANCE_NEAREST * angle_penalty(candidate.local_ccw_angle)
                })
                .collect();
            nearest_seam_layer(plan, scores)
        })
        .collect()
}

fn nearest_seam_layer(plan: &alignment::LayerPlan, scores: Vec<f32>) -> NearestSeamLayer {
    NearestSeamLayer {
        positions: plan
            .candidates
            .points
            .iter()
            .map(|candidate| {
                (
                    candidate.position.x,
                    candidate.position.y,
                    candidate.position.z,
                )
            })
            .collect(),
        scores,
        paint_states: plan
            .candidates
            .points
            .iter()
            .map(|candidate| candidate.paint)
            .collect(),
        overhangs: plan.overhangs.clone(),
        unsupported_distances: plan.unsupported_distances.clone(),
        embedded: plan.embedded_distances.clone(),
        perimeter_ranges: plan
            .candidates
            .perimeters
            .iter()
            .map(|perimeter| (perimeter.start_index, perimeter.end_index))
            .collect(),
        perimeter_of_candidate: plan
            .candidates
            .points
            .iter()
            .map(|candidate| candidate.perimeter_index)
            .collect(),
        ccw_angles: plan
            .candidates
            .points
            .iter()
            .map(|candidate| candidate.local_ccw_angle)
            .collect(),
        kdtree: std::cell::OnceCell::new(),
    }
}

fn candidate_penalty(
    candidate: &SeamCandidate,
    visibility: Option<&visibility::GlobalVisibility>,
) -> f32 {
    let visibility = visibility.map_or(0.0, |visibility| {
        let position = mesh::Vec3::new(
            candidate.position.x,
            candidate.position.y,
            candidate.position.z,
        );
        visibility.at(position)
    });
    visibility + ANGLE_IMPORTANCE_ALIGNED * angle_penalty(candidate.local_ccw_angle)
}

fn angle_penalty(angle: f32) -> f32 {
    let denominator = 3.0 * angle * angle + 1.0;
    // Upstream uses binary32 std::exp (SeamPlacer.cpp:75-89); route through the
    // deterministic binary32 port so native and WASM share the same bits.
    let exponent = crate::scalar_math::expf::exp(1.0 / denominator);
    let sigmoid_exponent = crate::scalar_math::expf::exp(-angle);
    let gaussian = (exponent - 1.0) / (crate::scalar_math::expf::exp(1.0) - 1.0);
    gaussian + 1.0 / (2.0 + sigmoid_exponent)
}
