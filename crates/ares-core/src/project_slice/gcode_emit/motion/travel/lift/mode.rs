use super::super::super::{EmitState, LiftMode};

/// `GCode::auto_lift_type` (`GCode.cpp:1209,6727`): Auto, Spiral and Slope
/// select the spiral eager lift; Normal and unknown values use a normal lift.
pub(in crate::project_slice::gcode_emit) fn auto_lift_type(
    z_hop_type: crate::ZHopType,
) -> LiftMode {
    match z_hop_type {
        crate::ZHopType::Auto | crate::ZHopType::Spiral | crate::ZHopType::Slope => {
            LiftMode::Spiral
        }
        crate::ZHopType::Normal => LiftMode::Normal,
    }
}

/// The lift type every retract path uses. `outgoing_lift_mode` is the local
/// `append_tcr` value captured from the outgoing filament (`GCode.cpp:1209`);
/// otherwise the layer-start `auto_lift_type` (`GCode.cpp:6727`) applies.
pub(super) fn auto_lift_mode(state: &EmitState) -> LiftMode {
    state.outgoing_lift_mode.unwrap_or(state.layer_lift_mode)
}
