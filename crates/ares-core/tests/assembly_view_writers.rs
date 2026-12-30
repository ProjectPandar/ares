//! Assembly transform writers (`Selection.cpp:1675-1679` scale): an instance scale updates the
//! assemble transformation's scaling factor, initializing it to identity + factor when absent.
use ares_core::{CoordinateType, PlaterSession};

const THREE_OBJECTS: &[u8] = include_bytes!(
    "../../../tests/parity/filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf"
);

fn column_length(matrix: [f64; 16], column: usize) -> f64 {
    let base = column * 4;
    (matrix[base] * matrix[base]
        + matrix[base + 1] * matrix[base + 1]
        + matrix[base + 2] * matrix[base + 2])
        .sqrt()
}

fn assert_assemble_scaling(
    before: (ares_core::Transform3d, [f64; 3]),
    after: (ares_core::Transform3d, [f64; 3]),
) {
    let matrix = after.0.to_column_major();
    for column in 0..3 {
        assert!(
            (column_length(matrix, column) - 2.0).abs() < 1e-6,
            "{matrix:?}"
        );
    }
    assert_eq!(after.1, before.1);
}

#[test]
fn scaling_an_instance_updates_the_assemble_scaling_factor() {
    let mut session = PlaterSession::load(THREE_OBJECTS.to_vec()).unwrap();
    let before = session.project().objects()[0].instances()[0]
        .assemble()
        .expect("initialized");
    assert_eq!(column_length(before.0.to_column_major(), 0), 1.0);
    session.scale_instance(0, 0, [2.0, 2.0, 2.0]).unwrap();
    let after = session.project().objects()[0].instances()[0]
        .assemble()
        .expect("initialized");
    assert_assemble_scaling(before, after);
}

#[test]
fn scaling_an_instance_in_object_coordinates_updates_the_assemble_scaling_factor() {
    let mut session = PlaterSession::load(THREE_OBJECTS.to_vec()).unwrap();
    let before = session.project().objects()[0].instances()[0]
        .assemble()
        .expect("initialized");
    assert_eq!(column_length(before.0.to_column_major(), 0), 1.0);
    session
        .scale_instance_in(0, 0, [2.0, 2.0, 2.0], CoordinateType::Object)
        .unwrap();
    let after = session.project().objects()[0].instances()[0]
        .assemble()
        .expect("initialized");
    assert_assemble_scaling(before, after);
}
