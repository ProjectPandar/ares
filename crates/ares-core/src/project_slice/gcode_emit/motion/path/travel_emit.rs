use super::super::format::Precision;

/// `GCodeWriter::travel_to_xy` (`GCodeWriter.cpp:873-890`): the writer subtracts its XY offset.
pub(in crate::project_slice::gcode_emit::motion) fn xy_with_comment(
    output: &mut Vec<u8>,
    state: &super::super::EmitState,
    (x, y): (f64, f64),
    feedrate: f64,
    (comment, precision): (&str, Precision),
) {
    output.extend_from_slice(b"G1 ");
    state.push_xy_words(output, (x, y), None, precision);
    output.extend_from_slice(b" F");
    state.feedrate.push(output, feedrate);
    output.extend_from_slice(comment.as_bytes());
    output.push(b'\n');
}

/// Writer-domain XYZ from `GCodeWriter.cpp::travel_to_xyz` (`Vec3d`), less the writer's XY
/// offset (`:1114`), represented by the existing double-coordinate `Point3d`.
pub(in crate::project_slice::gcode_emit::motion) fn xyz_with_comment(
    output: &mut Vec<u8>,
    state: &mut super::super::EmitState,
    crate::Point3d { x, y, z }: crate::Point3d,
    feedrate: f64,
    comment: &str,
) {
    output.extend_from_slice(b"G1 ");
    if state.spiral_vase && state.belt.is_some() && !state.spiral_vase_layer {
        output.extend_from_slice(
            state
                .spiral_travel_words(crate::Point3d::new(x, y, z))
                .as_bytes(),
        );
    } else {
        state.push_xy_words(output, (x, y), Some(z), state.configured_precision());
    }
    output.extend_from_slice(b" F");
    state.feedrate.push(output, feedrate);
    output.extend_from_slice(comment.as_bytes());
    output.push(b'\n');
    state.record_z(z);
}
