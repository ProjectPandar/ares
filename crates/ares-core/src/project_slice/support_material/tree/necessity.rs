//! `PrintObject::is_support_necessary:5289-5303`; check-only return at TreeSupport:1083.
use super::overhangs::SmartOverhangs;
use crate::{
    CancelToken, ObjectOptions, ObjectRef, PrintWarning, SliceError, SlicingNotificationType,
    WarningLevel, WarningLink,
    geometry::{ClipperError, CoordinateScale},
    project_slice::{
        belt::floor_context::BeltFloorContext, support_material::layer_input::LayerInput,
    },
};

pub(in crate::project_slice::support_material) fn is_support_necessary(
    (object, link_object): (&ObjectOptions, ObjectRef),
    layers: &[LayerInput<'_>],
    (extrusion_width, scale, tilt_slope): (f64, CoordinateScale, [f64; 2]),
    floor_at: impl Fn(usize) -> Option<(BeltFloorContext, f64)>,
    cancel: &CancelToken,
) -> Result<Option<PrintWarning>, SliceError> {
    let mut overhangs =
        SmartOverhangs::new(object, layers, (extrusion_width, scale), cancel, error)?;
    // The effective TreeAuto override is invocation-local, not a config mutation.
    overhangs.automatic = true;
    overhangs.detect_first_pass(floor_at, tilt_slope, cancel, error)?;
    let feature = if overhangs.has_sharp_tails {
        "floating regions"
    } else if overhangs.has_cantilever
        && overhangs.max_cantilever_distance > scale.scaled_delta(6.0)
    {
        "a floating cantilever"
    } else {
        return Ok(None);
    };
    // No propagation/finalization or installed support layers: scratch drops here.
    Ok(Some(PrintWarning {
        level: WarningLevel::NonCritical,
        message_type: SlicingNotificationType::NeedSupportOn,
        message: format!(
            "It seems object {} has {feature}. Please re-orient the object or enable support generation.",
            link_object.name
        ),
        link: Some(WarningLink::object(link_object)),
    }))
}

fn error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("tree support geometry: {error:?}"))
}
