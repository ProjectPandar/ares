//! Assembly transform writers (`Selection.cpp:1675-1679` scale, etc.) and scene exposure.
use ares_core::PlaterSession;

const TWO_OBJECTS: &[u8] = include_bytes!(
    "../../../tests/parity/filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf"
);

fn column_length(matrix: [f64; 16], column: usize) -> f64 {
    let base = column * 4;
    (matrix[base] * matrix[base]
        + matrix[base + 1] * matrix[base + 1]
        + matrix[base + 2] * matrix[base + 2])
        .sqrt()
}

#[test]
fn scaling_an_instance_updates_the_assemble_scaling_factor() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    let before = session.project().objects()[0].instances()[0]
        .assemble()
        .expect("initialized");
    assert_eq!(column_length(before.0.to_column_major(), 0), 1.0);
    session.scale_instance(0, 0, [2.0, 2.0, 2.0]).unwrap();
    let after = session.project().objects()[0].instances()[0]
        .assemble()
        .expect("initialized");
    let matrix = after.0.to_column_major();
    assert!((column_length(matrix, 0) - 2.0).abs() < 1e-6, "{matrix:?}");
    assert!((column_length(matrix, 1) - 2.0).abs() < 1e-6, "{matrix:?}");
    assert!((column_length(matrix, 2) - 2.0).abs() < 1e-6, "{matrix:?}");
    assert_eq!(after.1, before.1);
}
