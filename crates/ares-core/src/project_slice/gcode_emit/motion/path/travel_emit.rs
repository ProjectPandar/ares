use super::super::format::Precision;

/// `GCodeWriter::travel_to_xy` (`GCodeWriter.cpp:873-890`): the writer subtracts its XY offset.
#[inline]
pub(in crate::project_slice::gcode_emit::motion) fn xy_with_comment(
    output: &mut Vec<u8>,
    state: &super::super::EmitState,
    (x, y): (f64, f64),
    feedrate: f64,
    (comment, precision): (&str, Precision),
) {
    let mut buf = [0_u8; 224];
    buf[..3].copy_from_slice(b"G1 ");
    let mut pos = state.write_xy_words_at((&mut buf, 3), (x, y), None, precision);
    buf[pos] = b' ';
    buf[pos + 1] = b'F';
    pos = state.feedrate.write_at(&mut buf, pos + 2, feedrate);
    let cb = comment.as_bytes();
    if pos + cb.len() < buf.len() {
        buf[pos..pos + cb.len()].copy_from_slice(cb);
        buf[pos + cb.len()] = b'\n';
        output.extend_from_slice(&buf[..pos + cb.len() + 1]);
    } else {
        output.extend_from_slice(&buf[..pos]);
        output.extend_from_slice(cb);
        output.push(b'\n');
    }
}

/// Writer-domain XYZ from `GCodeWriter.cpp::travel_to_xyz` (`Vec3d`), less the writer's XY
/// offset (`:1114`), represented by the existing double-coordinate `Point3d`.
#[inline]
pub(in crate::project_slice::gcode_emit::motion) fn xyz_with_comment(
    output: &mut Vec<u8>,
    state: &mut super::super::EmitState,
    crate::Point3d { x, y, z }: crate::Point3d,
    feedrate: f64,
    comment: &str,
) {
    if state.spiral_vase && state.belt.is_some() && !state.spiral_vase_layer {
        output.extend_from_slice(b"G1 ");
        output.extend_from_slice(
            state
                .spiral_travel_words(crate::Point3d::new(x, y, z))
                .as_bytes(),
        );
        output.extend_from_slice(b" F");
        state.feedrate.push(output, feedrate);
        output.extend_from_slice(comment.as_bytes());
        output.push(b'\n');
        state.record_z(z);
        return;
    }
    let mut buf = [0_u8; 256];
    buf[..3].copy_from_slice(b"G1 ");
    let mut pos =
        state.write_xy_words_at((&mut buf, 3), (x, y), Some(z), state.configured_precision());
    buf[pos] = b' ';
    buf[pos + 1] = b'F';
    pos = state.feedrate.write_at(&mut buf, pos + 2, feedrate);
    let cb = comment.as_bytes();
    if pos + cb.len() < buf.len() {
        buf[pos..pos + cb.len()].copy_from_slice(cb);
        buf[pos + cb.len()] = b'\n';
        output.extend_from_slice(&buf[..pos + cb.len() + 1]);
    } else {
        output.extend_from_slice(&buf[..pos]);
        output.extend_from_slice(cb);
        output.push(b'\n');
    }
    state.record_z(z);
}

/// `GCodeWriter::travel_to_xyz` (`GCodeWriter.cpp:1112-1139 (v2.5.5)`):
/// a lifted nozzle that must end lower travels at the lifted height and
/// descends at the target; the Z move is emitted through the writer's
/// `_travel_to_z` path (axis remap/belt aware, like `tower::writer_z`).
pub(in crate::project_slice::gcode_emit::motion) fn descend_after_xy(
    output: &mut Vec<u8>,
    state: &mut super::super::EmitState,
    (x, y, z): (f64, f64, f64),
    feedrate: f64,
    comment: &str,
) {
    let precision = state.configured_precision();
    xy_with_comment(output, state, (x, y), feedrate, (comment, precision));
    state.x = x;
    state.y = y;
    super::super::tower::writer_z(output, state, z, comment.trim_start_matches(" ; "), true);
}
