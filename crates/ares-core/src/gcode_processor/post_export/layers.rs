//! Viewer layer numbering and Z (`libvgcode/src/Layers.cpp:27-51`,
//! `LibVGCodeWrapper.cpp:249-277`).

use crate::ExtrusionRole;
use crate::gcode_processor::{ChunkedMoves, EMoveType};
use crate::project::Transform3d;

/// Distinct viewer layers and the last layer's last non-custom extrusion Z.
pub(super) fn viewer_layers(
    moves: &ChunkedMoves,
    transform: Option<Transform3d>,
) -> (usize, Option<f64>) {
    let mut skip_first = true;
    let mut source_layer = None;
    let mut layer_z = 0.0_f32;
    let mut last_z = None;
    let mut layers = 0usize;
    for current in moves.iter() {
        if std::mem::take(&mut skip_first) {
            continue;
        }
        if source_layer != Some(current.layer_id) {
            if source_layer.is_some() {
                last_z = Some(layer_z);
            }
            source_layer = Some(current.layer_id);
            layers += 1;
            layer_z = 0.0;
        }
        if current.move_type == EMoveType::Extrude
            && current.extrusion_role != ExtrusionRole::Custom
        {
            layer_z = transform.map_or(current.position, |t| {
                transform_position_f32(t, current.position)
            })[2];
        }
    }
    if source_layer.is_some() {
        last_z = Some(layer_z);
    }
    (layers, last_z.map(f64::from))
}

pub(super) fn transform_position_f32(transform: Transform3d, position: [f32; 3]) -> [f32; 3] {
    let m = transform.as_matrix();
    let [x, y, z] = position.map(f64::from);
    [
        (m[0][0] * x + m[0][1] * y + m[0][2] * z + m[0][3]) as f32,
        (m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3]) as f32,
        (m[2][0] * x + m[2][1] * y + m[2][2] * z + m[2][3]) as f32,
    ]
}
