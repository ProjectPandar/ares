// Source boundary: OrcaSlicer v2.4.2 `LayerRegion::make_perimeters` and the
// classic-perimeter prefix through pre-medial gap-domain simplification.

pub(in crate::project_slice) mod chained_loops;
mod counterbore;
pub(in crate::project_slice) mod entity_collections;
pub(super) mod extra_perimeters;
mod fuzzy_skin;
pub(in crate::project_slice) mod gap_domain;
pub(in crate::project_slice) mod gap_extrusion;
pub(in crate::project_slice) mod hierarchy;
pub(in crate::project_slice) mod infill_boundary;
pub(in crate::project_slice) mod materialize;
pub(in crate::project_slice) mod medial_gap;
pub(in crate::project_slice) mod onion;
pub(in crate::project_slice) mod perimeter_append;
mod preflight;
pub(in crate::project_slice) mod prelude;
pub(in crate::project_slice) mod shortest_path;
pub(in crate::project_slice) mod top_split;
pub(in crate::project_slice) mod traversal;
mod types;

pub(in crate::project_slice) use chained_loops::PreparedPostClassicChainedLoops;
pub(in crate::project_slice) use entity_collections::PreparedPostClassicEntityCollections;
pub(in crate::project_slice) use gap_domain::PreparedPostClassicGapDomain;
pub(in crate::project_slice) use gap_extrusion::PreparedPostClassicGapExtrusion;
pub(in crate::project_slice) use hierarchy::PreparedPostClassicHierarchy;
pub(in crate::project_slice) use infill_boundary::PreparedPostClassicInfillBoundary;
pub(in crate::project_slice) use materialize::PreparedPostClassicRawPaths;
pub(in crate::project_slice) use medial_gap::PreparedPostClassicMedialGap;
pub(in crate::project_slice) use onion::PreparedPostClassicOnion;
pub(in crate::project_slice) use perimeter_append::PreparedPostClassicPerimeterAppend;
pub(in crate::project_slice) use top_split::PreparedPostClassicTopSplit;
pub(in crate::project_slice) use top_split::{
    ClassicTopSplitRecord, PostClassicTopSplitPrintObject,
};
pub(in crate::project_slice) use traversal::{
    PostClassicTraversalPrintObject, PreparedPostClassicTraversal,
};
pub(in crate::project_slice) use types::{
    ClassicPreludeRecord, PostClassicPreludePrintObject, PreparedPostClassicPrelude,
};

use crate::SliceError;

use super::PreparedPostPerimeterInputs;
use preflight::ClassicValidationContext;

pub(super) fn finish_classic_prelude(
    prepared: PreparedPostPerimeterInputs,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicPrelude, SliceError> {
    cancel.check()?;
    let enable_arc_fitting = prepared
        .resolved
        .views
        .full
        .process
        .gcode
        .enable_arc_fitting
        == crate::ArcFittingMode::Enabled;
    let resolution = prepared.resolved.views.full.process.print.resolution.0;
    let validated = preflight::validate_project(
        &prepared.objects,
        ClassicValidationContext {
            settings: &prepared.resolved.views.full,
            resolved_objects: &prepared.resolved.objects,
            enable_arc_fitting,
            resolution,
            spiral_mode: prepared.resolved.views.full.process.print.spiral_mode.0,
            nozzle_diameters: &prepared.resolved.views.full.project.print.nozzle_diameter,
            scale: prepared.scale,
            cancel,
        },
    )?;
    let objects = prepared
        .objects
        .into_iter()
        .zip(validated)
        .map(|(mut object, validated)| {
            let records = prelude::prepare_object(&mut object, validated, prepared.scale, cancel)?;
            Ok(PostClassicPreludePrintObject { object, records })
        })
        .collect::<Result<Vec<_>, SliceError>>()?;

    Ok(PreparedPostClassicPrelude {
        project: prepared.project,
        resolved: Box::new(prepared.resolved),
        config_block: prepared.config_block,
        scale: prepared.scale,
        objects,
    })
}

pub(super) fn finish_classic_top_split(
    prepared: PreparedPostClassicPrelude,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicTopSplit, SliceError> {
    top_split::finish(prepared, cancel)
}

pub(super) fn finish_classic_onion(
    prepared: PreparedPostClassicTopSplit,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicOnion, SliceError> {
    onion::finish(prepared, cancel)
}

pub(super) fn finish_classic_hierarchy(
    prepared: PreparedPostClassicOnion,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicHierarchy, SliceError> {
    hierarchy::finish(prepared, cancel)
}

pub(super) fn finish_classic_traversal(
    prepared: PreparedPostClassicHierarchy,
    cancel: &crate::CancelToken,
    calibration: Option<crate::CalibParams>,
) -> Result<PreparedPostClassicTraversal, SliceError> {
    traversal::finish(prepared, cancel, calibration)
}

pub(super) fn finish_classic_raw_paths(
    prepared: Box<PreparedPostClassicTraversal>,
    context: &mut crate::SlicerContext,
) -> Result<PreparedPostClassicRawPaths, SliceError> {
    materialize::finish(prepared, context)
}

pub(super) fn finish_classic_chained_loops(
    prepared: PreparedPostClassicRawPaths,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicChainedLoops, SliceError> {
    chained_loops::finish(prepared, cancel)
}

pub(super) fn finish_classic_entity_collections(
    prepared: PreparedPostClassicChainedLoops,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicEntityCollections, SliceError> {
    entity_collections::finish(prepared, cancel)
}

pub(super) fn finish_classic_perimeter_append(
    prepared: PreparedPostClassicEntityCollections,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicPerimeterAppend, SliceError> {
    perimeter_append::finish(prepared, cancel)
}

pub(super) fn finish_classic_gap_domain(
    prepared: PreparedPostClassicPerimeterAppend,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicGapDomain, SliceError> {
    gap_domain::finish(prepared, cancel)
}

pub(super) fn finish_classic_medial_gap(
    prepared: PreparedPostClassicGapDomain,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicMedialGap, SliceError> {
    medial_gap::finish(prepared, cancel)
}

pub(super) fn finish_classic_gap_extrusion(
    prepared: PreparedPostClassicMedialGap,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicGapExtrusion, SliceError> {
    gap_extrusion::finish(prepared, cancel)
}

pub(super) fn finish_classic_infill_boundary(
    prepared: PreparedPostClassicGapExtrusion,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicInfillBoundary, SliceError> {
    infill_boundary::finish(prepared, cancel)
}

pub(super) fn finish_arachne_only_infill_boundary(
    prepared: PreparedPostClassicPrelude,
    calibration: Option<crate::CalibParams>,
) -> Result<PreparedPostClassicInfillBoundary, SliceError> {
    top_split::config::validate_project(&prepared)?;
    for object in &prepared.objects {
        for input in object.object.as_parts().1.iter().flatten() {
            let region = object.object.region_options(input);
            let density = region.sparse_infill_density.0;
            if !density.is_finite() || !(0.0..=100.0).contains(&density) {
                return Err(SliceError::InvalidInput(
                    "invalid Orca option sparse_infill_density".to_owned(),
                ));
            }
            gap_extrusion::preflight::validate_threshold(
                region.filter_out_gap_fill.0,
                prepared.scale,
            )?;
        }
    }
    let PreparedPostClassicPrelude {
        project,
        resolved,
        config_block,
        scale,
        objects,
    } = prepared;
    let mut boundary_objects = Vec::with_capacity(objects.len());
    let mut traversal_objects = Vec::with_capacity(objects.len());
    for prelude_obj in objects {
        let len = prelude_obj.records.len();
        let (source_object_index, _) = prelude_obj.object.identity();
        let raft_layers = resolved
            .objects
            .iter()
            .find(|object| object.source_object_index == source_object_index)
            .expect("O5 object retains its resolved source")
            .object
            .raft_layers
            .0;
        let input_object = &prelude_obj.object;
        let (post_regions, _) = input_object.object.as_parts();
        let (plan, _, _) = post_regions.as_parts();
        let inputs = input_object.as_parts().1;
        let mut boundary_records = Vec::with_capacity(len);
        let mut traversal_records = Vec::with_capacity(len);
        for (slot, input) in prelude_obj.records.iter().zip(inputs) {
            if let (Some(_), Some(input)) = (slot, input) {
                let region = input_object.region_options(input);
                boundary_records.push(Some(infill_boundary::PreparedInfillBoundaryRecord {
                    surfaces: Vec::new(),
                    fill_surfaces: Vec::new(),
                    fill_no_overlap: Vec::new(),
                    overlap: Vec::new(),
                }));
                traversal_records.push(Some(traversal::ClassicTraversalRecord {
                    surfaces: Vec::new(),
                    layer_index: input.planned_layer_index,
                    layer_id: input.layer_id,
                    layer_height: input.layer_height,
                    slice_z: plan.layers[input.planned_layer_index].slice_z,
                    fuzzy_skin: super::arachne::fuzzy::Regions::default(),
                    overhang_flow: input.overhang_flow,
                    ext_perimeter_flow: input.ext_perimeter_flow,
                    scale,
                    branch: traversal::PendingPathBranch::from_operands(
                        region.detect_overhang_wall.0,
                        input.layer_id,
                        raft_layers,
                    ),
                }));
            } else {
                boundary_records.push(None);
                traversal_records.push(None);
            }
        }
        boundary_objects.push(infill_boundary::PreparedInfillBoundaryObject {
            records: boundary_records,
        });
        let top_split_obj = PostClassicTopSplitPrintObject {
            predecessor: prelude_obj,
            records: vec![None; len],
        };
        let onion_obj = onion::PostClassicOnionPrintObject {
            predecessor: top_split_obj,
            records: vec![None; len],
        };
        let hierarchy_obj = hierarchy::PostClassicHierarchyPrintObject {
            predecessor: onion_obj,
            records: vec![None; len],
        };
        traversal_objects.push(PostClassicTraversalPrintObject {
            predecessor: hierarchy_obj,
            records: traversal_records,
        });
    }
    Ok(PreparedPostClassicInfillBoundary {
        predecessor: Box::new(PreparedPostClassicTraversal {
            project,
            resolved,
            config_block,
            scale,
            objects: traversal_objects,
            adaptive_octrees: crate::fill::adaptive::AdaptiveOctreeCache::new(),
            placeholder_cache:
                crate::project_slice::gcode_emit::placeholders::PlaceholderCache::default(),
            calibration,
        }),
        objects: boundary_objects,
    })
}
