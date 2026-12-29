//! Firmware-retraction G10/G11 emulation (`GCodeProcessor.cpp:4873-4893`):
//! expand to a fake G1 with the literal E word and the
//! retraction/deretraction feedrate.

use super::super::motion_util::{has_word, is_command, word};
use super::MotionKind;
use super::MotionState;

pub(in crate::project_slice::gcode_emit::processor) fn rrf_g10_parameters(code: &str) -> bool {
    ['P', 'R', 'S', 'L']
        .into_iter()
        .any(|letter| has_word(code, letter))
        || ['X', 'Y', 'Z']
            .into_iter()
            .any(|letter| word(code, letter).is_some())
}

pub(super) fn emulate_firmware_retraction(
    state: &mut MotionState,
    command: &str,
) -> Option<super::MotionBlock> {
    let is_g10 = is_command(command, "G10");
    let (e_value, feedrate) = if is_g10 {
        state.retraction.g10(state.active_extruder)
    } else {
        state.retraction.g11(state.active_extruder)
    };
    let mut fake = String::from("G1");
    fake.push_str(&format!(" E{e_value}"));
    fake.push_str(&format!(" F{feedrate}"));
    let modal_feedrate = state.feedrate;
    let block = state.motion(&fake).map(|mut block| {
        block.kind = if is_g10 {
            MotionKind::Regular
        } else {
            MotionKind::Unretract
        };
        block
    });
    state.feedrate = modal_feedrate;
    block
}
