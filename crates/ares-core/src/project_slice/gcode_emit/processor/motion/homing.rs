//! G28 homing expansion (`GCodeProcessor::process_gcode` dispatches G28
//! as a synthetic G1 move over the homed axes).

use super::MotionState;

pub(super) fn homing_g1(homed: [bool; 3]) -> String {
    let found = homed.into_iter().any(|axis| axis);
    let mut homing = String::from("G1");
    for (axis, homed) in ['X', 'Y', 'Z'].into_iter().zip(homed) {
        if !found || homed {
            homing.push(' ');
            homing.push(axis);
            homing.push('0');
        }
    }
    homing
}

pub(super) fn reset_axis_known(state: &mut MotionState, homed: [bool; 3]) {
    let found = homed.into_iter().any(|axis| axis);
    for (index, homed) in homed.into_iter().enumerate() {
        if !found || homed {
            state.axis_position_known[index] = false;
            state.axis_origin_known[index] = true;
        }
    }
}
