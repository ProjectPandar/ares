mod alignment;
pub(in crate::project_slice) mod fitting;
pub(in crate::project_slice) mod kdtree;
mod mesh;
pub(super) mod paint;
mod placement;
pub(super) mod precise_seam;
mod precise_seam_warnings;
mod runtime;
mod sampling;
mod short_edge_collapse;
mod spatial;
mod spline;
mod split;
mod visibility;

use std::{collections::BTreeMap, sync::Arc};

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
) -> Result<Option<String>, SliceError> {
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
    if !placements.iter().any(Option::is_some) {
        return precise_seam_warnings::evaluate_without_placement(
            &prepared.objects,
            traversal,
            nozzle_diameter,
            cancel,
        );
    }

    // `SeamPlacer.cpp::compute_global_occlusion` uses each PrintObject's
    // `trafo_sliced`, including its belt rotation and lift.
    let mut visibility_slots = Vec::with_capacity(placements.len());
    let mut unique_keys = BTreeMap::new();
    let mut unique_jobs = Vec::new();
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
            visibility_slots.push(None);
            continue;
        }
        let (_, group) = traversal.print_object_config(object_index);
        let front_bias =
            placement.is_some_and(|mode| mode == crate::ProcessSeamPosition::AlignedBack);
        let key = (group.representative, front_bias);
        let job_idx = *unique_keys.entry(key).or_insert_with(|| {
            let idx = unique_jobs.len();
            unique_jobs.push((object_index, front_bias));
            idx
        });
        visibility_slots.push(Some(job_idx));
    }
    let built_visibilities =
        crate::parallel::par_map_try(unique_jobs, cancel, |(object_index, front_bias)| {
            let (source, group) = traversal.print_object_config(object_index);
            let object = &traversal.project.objects()[source.source_object_index];
            let transform = traversal.objects[object_index]
                .belt_slice_transform()
                .unwrap_or_else(|| mesh::centered_transform(object, group, traversal.scale));
            let mesh = mesh::TriangleMesh::from_object(object, transform);
            if mesh.triangles.is_empty() {
                Ok(None)
            } else {
                Ok(Some(Arc::new(visibility::GlobalVisibility::from_mesh(
                    mesh,
                    VISIBILITY_SAMPLE_COUNT,
                    front_bias,
                    cancel,
                )?)))
            }
        })?;
    let visibilities = visibility_slots
        .into_iter()
        .map(|slot| slot.and_then(|idx| built_visibilities[idx].as_ref().map(Arc::clone)))
        .collect::<Vec<_>>();
    let precise_warnings = precise_seam_warnings::register(traversal);
    let mut nearest_seam_plans = std::mem::take(&mut prepared.nearest_seam_plans);
    nearest_seam_plans.resize_with(placements.len(), Vec::new);
    apply_objects(
        &mut prepared.objects,
        traversal,
        SeamObjectSettings {
            placements: &placements,
            visibilities: &visibilities,
            nozzle_diameter,
            precise_warnings: &precise_warnings,
            cancel,
        },
        &mut nearest_seam_plans,
    )?;
    prepared.nearest_seam_plans = nearest_seam_plans;
    Ok(precise_seam_warnings::warning_text(
        traversal,
        &precise_warnings,
    ))
}

/// Inputs from `SeamPlacer.cpp::SeamPlacer::init object choices and visibility`.
struct SeamObjectSettings<'a> {
    placements: &'a [Option<ProcessSeamPosition>],
    visibilities: &'a [Option<Arc<visibility::GlobalVisibility>>],
    nozzle_diameter: f32,
    precise_warnings: &'a precise_seam::PreciseSeamWarnings,
    cancel: &'a CancelToken,
}

fn apply_objects(
    objects: &mut [Vec<OrderedExtrusionLayer>],
    traversal: &PreparedPostClassicTraversal,
    SeamObjectSettings {
        placements,
        visibilities,
        nozzle_diameter,
        precise_warnings,
        cancel,
    }: SeamObjectSettings<'_>,
    nearest_plans: &mut [Vec<NearestSeamLayer>],
) -> Result<(), SliceError> {
    let mut pairs = objects
        .iter_mut()
        .zip(nearest_plans.iter_mut())
        .collect::<Vec<_>>();
    crate::parallel::par_for_each_mut_try(
        &mut pairs,
        cancel,
        |object_index, (layers, nearest_plan)| {
            let Some(placement) = placements[object_index] else {
                return Ok(());
            };
            let visibility = visibilities[object_index].as_deref();
            if visibility.is_none()
                && !matches!(
                    placement,
                    ProcessSeamPosition::Back | ProcessSeamPosition::Random
                )
            {
                precise_seam_warnings::evaluate_object_warnings(
                    layers,
                    traversal,
                    object_index,
                    (nozzle_diameter, precise_warnings, cancel),
                )?;
                return Ok(());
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
                (source.source_object_index, precise_transform),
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
                    warnings: precise_warnings,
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
                    **nearest_plan = nearest_seam_data(plans);
                    return Ok(());
                }
            }
            restore_precise_seam(&mut plans);
            let staggered = traversal
                .print_object_config(object_index)
                .0
                .object
                .staggered_inner_seams
                .0;
            let slicing = traversal.objects[object_index].slicing_parameters();
            let raft_layers = slicing.base_raft_layers + slicing.interface_raft_layers;
            // `SeamPlacer.cpp:2328-2329`: both normal layers (`id = index + raft_layers`,
            // `layers.rs:221`) and loaded layers (`load/build.rs` preserves `layer_id`,
            // validated below the layer count with raft loading refused) index the
            // plan directly by `layer->id() - raft_layers`.
            crate::parallel::par_for_each_mut_try(layers, cancel, |layer_idx, layer| {
                let layer_id = traversal.objects[object_index].physical_layers()[layer_idx].id;
                let plan_index = layer_id - raft_layers;
                placement::place_layer(
                    layer,
                    &plans[plan_index],
                    plan_index != layer_idx,
                    staggered,
                    traversal.scale,
                );
                Ok(())
            })
        },
    )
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

fn nearest_seam_data(plans: Vec<alignment::LayerPlan>) -> Vec<NearestSeamLayer> {
    plans.into_iter().map(nearest_seam_layer).collect()
}

fn nearest_seam_layer(plan: alignment::LayerPlan) -> NearestSeamLayer {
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
        scores: plan.scores,
        paint_states: plan
            .candidates
            .points
            .iter()
            .map(|candidate| candidate.paint)
            .collect(),
        overhangs: plan.overhangs,
        unsupported_distances: plan.unsupported_distances,
        embedded: plan.embedded_distances,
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
    placement: ProcessSeamPosition,
) -> f32 {
    let visibility = visibility.map_or(0.0, |visibility| {
        let position = mesh::Vec3::new(
            candidate.position.x,
            candidate.position.y,
            candidate.position.z,
        );
        visibility.at(position)
    });
    let angle_weight = if placement == ProcessSeamPosition::Nearest {
        ANGLE_IMPORTANCE_NEAREST
    } else {
        ANGLE_IMPORTANCE_ALIGNED
    };
    visibility + angle_weight * angle_penalty(candidate.local_ccw_angle)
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
