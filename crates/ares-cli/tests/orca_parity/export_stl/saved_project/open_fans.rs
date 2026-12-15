use super::{compare_export, unchanged::saved_project};

fn compare_overhang(args: &[&str], payload: &str, repair: bool) {
    let Some(runner) = saved_project("overhang.stl") else {
        return;
    };
    compare_export(&runner, args, payload, repair);
}

#[test]
fn repair_separates_open_and_closed_vertex_fans_in_saved_3mf() {
    compare_overhang(&["--export-3mf", "model.3mf"], "out/model.3mf", true);
}

#[test]
fn repair_preserves_bent_roof_triangles_in_saved_stl() {
    compare_overhang(&["--export-stl"], "out/stl/obj_1_overhang.stl", true);
}

#[test]
fn repair_preserves_bent_roof_triangles_in_saved_stls() {
    compare_overhang(
        &["--export-stls", "plurals"],
        "plurals/obj_1_overhang.stl",
        true,
    );
}

#[test]
fn export_3mf_preserves_open_roof_indices_without_repair() {
    compare_overhang(&["--export-3mf", "model.3mf"], "out/model.3mf", false);
}

#[test]
fn export_stl_preserves_open_roofs_without_repair() {
    compare_overhang(&["--export-stl"], "out/stl/obj_1_overhang.stl", false);
}

#[test]
fn export_stls_preserves_open_roofs_without_repair() {
    compare_overhang(
        &["--export-stls", "plurals"],
        "plurals/obj_1_overhang.stl",
        false,
    );
}
