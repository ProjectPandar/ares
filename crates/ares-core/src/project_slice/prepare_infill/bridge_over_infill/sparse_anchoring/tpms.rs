//! Origin-aligned sparse anchors (`Fill.cpp:1650–1680`).

use crate::{
    ProcessInfillPattern, SliceError,
    fill::adaptive_infill_field::AdaptiveInfillFields,
    geometry::Polyline,
    project_slice::{
        fill_entities::{gyroid, tpms_d, tpms_fk},
        group_fills::{SurfaceFill, SurfaceFillPattern},
        perimeters::classic::traversal::types::PreparedPostClassicTraversal,
        prepare_infill::external_surfaces::LayerBodyBounds,
    },
};

pub(super) fn append(
    mut fill: SurfaceFill,
    traversal: &PreparedPostClassicTraversal,
    (object_index, layer_index, z): (usize, usize, f64),
    (adaptive_fields, body_bounds): (&AdaptiveInfillFields, LayerBodyBounds<'_>),
    result: &mut Vec<Polyline>,
) -> Result<(), SliceError> {
    let adaptive_field = adaptive_fields.get(fill.params.adaptive_infill_mode);
    let prepared = &traversal.objects[object_index].predecessor.predecessor;
    let prelude = &prepared.predecessor.predecessor.object;
    let (plan, _, _) = prelude.as_parts().0.as_parts().0.as_parts();
    let layer = (z, plan.layers[layer_index].height);
    let frame = (traversal.scale, body_bounds);
    fill.params.overlap = 0.0;
    let paths = match fill.params.pattern {
        SurfaceFillPattern::Configured(ProcessInfillPattern::TpmsD) => {
            tpms_d::polylines(&fill, layer, adaptive_field, frame)?
        }
        SurfaceFillPattern::Configured(ProcessInfillPattern::TpmsFk) => {
            tpms_fk::polylines(&fill, layer, adaptive_field, frame)?
        }
        SurfaceFillPattern::Configured(ProcessInfillPattern::Gyroid) => {
            // Keep the anchor caller's flow height for non-adaptive Gyroid.
            let layer = if adaptive_field.is_none() {
                (z, f64::from(fill.params.flow.height))
            } else {
                layer
            };
            gyroid::polylines(&fill, layer, adaptive_field, frame)?
        }
        _ => unreachable!("only origin-aligned sparse patterns reach this adapter"),
    };
    result.extend(paths);
    Ok(())
}
