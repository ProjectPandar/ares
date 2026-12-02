mod anchor_projection;
mod candidate_expansion;
mod extra_bridge;
mod surface_rewrite;

use crate::{
    CancelToken, SliceError,
    geometry::ClipperError,
    project_slice::{
        fill_entities::adaptive::{self, SupportPreparation},
        prepare_infill::external_surfaces::PreparedPostExternalSurfaces,
        region_slices::RegionSurfaceKind,
    },
};

use super::{CandidateSource, PreparedPostBridgeCandidates, types::BridgeCandidateObject};
use candidate_expansion::{LightningConfiguration, build_lightning_generator};

pub(in crate::project_slice) struct PreparedPostBridgeOverInfill {
    pub(in crate::project_slice) predecessor: PreparedPostExternalSurfaces,
    /// `prepare_lightning_infill_data` per object — the generator built on the
    /// expanded surfaces, shared between anchoring and the `fill_entities`
    /// emit (`PrintObject.cpp:2711` builds it once and `make_fills` reuses it).
    pub(in crate::project_slice) lightning_generators:
        Vec<Option<std::rc::Rc<crate::fill::lightning::generator::Generator>>>,
    /// `prepare_adaptive_infill_fields` per object (`PrintObject.cpp:3365`).
    pub(in crate::project_slice) adaptive_infill_fields:
        Vec<crate::fill::adaptive_infill_field::AdaptiveInfillFields>,
}

pub(in crate::project_slice) fn prepare(
    predecessor: PreparedPostBridgeCandidates,
    cancel: &CancelToken,
) -> Result<PreparedPostBridgeOverInfill, SliceError> {
    cancel.check()?;
    let PreparedPostBridgeCandidates {
        mut predecessor,
        mut objects,
    } = predecessor;
    validate_capabilities(&predecessor, &objects)?;
    candidate_expansion::prepare(&predecessor, &mut objects, cancel)?;
    cancel.check()?;
    surface_rewrite::prepare(&mut predecessor, &objects, cancel)?;
    cancel.check()?;
    extra_bridge::prepare(&mut predecessor)?;
    cancel.check()?;
    let lightning_generators = objects
        .iter()
        .map(|object| object.lightning_generator.clone())
        .collect();
    let adaptive_infill_fields = objects
        .into_iter()
        .map(|object| object.adaptive_infill_fields)
        .collect();
    Ok(PreparedPostBridgeOverInfill {
        predecessor,
        lightning_generators,
        adaptive_infill_fields,
    })
}

/// Refresh the fill generator inputs that were derived before a hook edited the final surfaces.
pub(in crate::project_slice) fn refresh_edited_object(
    prepared: &mut PreparedPostBridgeOverInfill,
    object_index: usize,
) -> Result<(), SliceError> {
    let external = &mut prepared.predecessor;
    let horizontal = &external.predecessor;
    let traversal = &horizontal.predecessor;
    let prelude = &traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let (plan, _, regions) = prelude.object.as_parts().0.as_parts();
    let object = &horizontal.objects[object_index];
    let (resolved, _) = traversal.print_object_config(object_index);
    prepared.lightning_generators[object_index] = build_lightning_generator(
        &Default::default(),
        object,
        regions,
        prelude,
        LightningConfiguration {
            nozzles: &traversal.resolved.views.full.project.print.nozzle_diameter,
            object_options: &resolved.object,
            scale: traversal.scale,
        },
    )?;

    let spacing = adaptive::object_spacings(traversal, prelude, &object.records, plan.layers.len());
    let bridges =
        object
            .records
            .iter()
            .zip(&prelude.records)
            .filter_map(|(record, input)| Some((record.as_ref()?, input.as_ref()?.current)))
            .flat_map(|(record, slot)| {
                record.fill_surfaces.iter().enumerate().filter_map(
                    move |(surface_index, surface)| {
                        (surface.as_parts().0 == RegionSurfaceKind::InternalBridge).then_some(
                            CandidateSource {
                                layer_index: slot.layer_index,
                                region_index: slot.region_index,
                                surface_index,
                            },
                        )
                    },
                )
            });
    traversal.adaptive_octrees.invalidate_object(object_index);
    adaptive::prepare_octrees(SupportPreparation {
        traversal,
        object_index,
        bridges,
        horizontal: object,
        prelude,
        spacing: &spacing,
    })?;
    external.object_spacings[object_index] = spacing;
    Ok(())
}

fn validate_capabilities(
    predecessor: &PreparedPostExternalSurfaces,
    objects: &[BridgeCandidateObject],
) -> Result<(), SliceError> {
    let _ = (predecessor, objects);
    // `sparse_infill_pattern=lightning` is now ported — the
    // `has_lightning_infill` gate upstream only selects the generator build
    // path, it does not reject bridge-over-infill (`PrintObject.cpp:2593`).
    Ok(())
}

pub(super) fn geometry_error(error: ClipperError) -> SliceError {
    match error {
        ClipperError::CoordinateOutOfRange => SliceError::InvalidInput(
            "bridge-over-infill coordinate is outside the supported Clipper range".to_owned(),
        ),
    }
}
