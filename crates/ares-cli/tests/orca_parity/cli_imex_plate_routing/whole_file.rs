use super::{FIXTURES, slice_pair};
use crate::golden;

fn assert_parallel_export(case: &str, routing_line: &str) {
    let mut matrices = Vec::new();
    for volume_type in ["standard", "high-flow"] {
        let label = format!("{case}-{volume_type}");
        let input = std::fs::read(format!("{FIXTURES}/whole-file/{label}.3mf")).unwrap();
        let Some([(_, native), (_, ares)]) = slice_pair(&label, &input, 0) else {
            return;
        };
        let native = native.unwrap();
        let ares = ares.unwrap();
        assert!(native.lines().any(|line| line == routing_line), "{label}");
        golden::compare_ordered_bytes_generator_only(native.as_bytes(), ares.as_bytes())
            .unwrap_or_else(|error| panic!("{label}: {error}"));
        let matrix = native
            .lines()
            .find_map(|line| line.strip_prefix("; flush_volumes_matrix = "))
            .unwrap();
        matrices.push(matrix.to_owned());
    }
    assert_ne!(matrices[0], matrices[1], "{case} flush matrix");
}

#[test]
fn idex_copy_exports_with_preserved_and_rebuilt_flush_matrices() {
    assert_parallel_export("idex-copy", "SET_PRINT_MODE MODE=COPY");
}

#[test]
fn idex_mirror_exports_in_the_firmware_frame_with_both_flush_matrices() {
    assert_parallel_export(
        "idex-mirror-firmware",
        "EXCLUDE_OBJECT_DEFINE NAME=cube10.stl_id_0_copy_0 CENTER=45,85 POLYGON=[[40,80],[50,80],[50,90],[40,90],[40,80]]",
    );
}

#[test]
fn dual_gantry_mirror_exports_with_preserved_and_rebuilt_flush_matrices() {
    assert_parallel_export("dual-gantry-mirror", "SET_PRINT_MODE MODE=MIRROR");
}

#[test]
fn iqex_multicolor_copy_exports_with_preserved_and_rebuilt_flush_matrices() {
    assert_parallel_export(
        "iqex-multicolor-copy",
        "SET_PRINT_MODE MODE=MULTICOLOR_COPY01",
    );
}
