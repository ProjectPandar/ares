use super::{super::super::EmitState, is_allowed_at, z_feedrate};

/// The spiral-vase branch of `GCodeWriter::lazy_lift` (`GCodeWriter.cpp:917-924`).
pub(in crate::project_slice::gcode_emit::motion::travel) fn append(
    output: &mut Vec<u8>,
    state: &mut EmitState,
) {
    // `must_skip_lift_now` (`GCodeWriter.cpp:53-56`): no belt lift from an unclear position.
    if (state.belt.is_some() && !state.positioned)
        || state.options.z_hop <= 0.0
        || !(state.options.retraction_length > 0.0 || state.options.use_firmware_retraction)
        || !is_allowed_at(state, state.writer_z.unwrap_or(state.layer_z))
    {
        return;
    }
    let feedrate = z_feedrate(state);
    let raised = state.writer_z.unwrap_or(state.layer_z) + state.options.z_hop;
    let words = state.z_words(raised);
    let formatted_feedrate = state.feedrate.format(feedrate);
    let comment = if state.options.gcode_comments {
        " ; lift Z"
    } else {
        ""
    };
    output.extend_from_slice(format!("G1 {words} F{formatted_feedrate}{comment}\n").as_bytes());
    state.current_feedrate = feedrate;
    state.record_z(raised);
    state.lifted = true;
    state.lifted_amount = state.options.z_hop;
}
