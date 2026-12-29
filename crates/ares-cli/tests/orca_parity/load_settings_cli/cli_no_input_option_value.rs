//! ARD-0133: an option value may consume the only input path.
#![cfg(target_os = "linux")]

use super::argv_case_support::{base_args, case, compare, stage};

fn path_arg(path: &std::path::Path) -> String {
    path.display().to_string()
}

#[test]
fn swallowed_input_export_settings_and_stl_matches_native() {
    let root = case("swallow-settings-stl-");
    let input = stage(&root, "modifier-bottom-shell/classic-zero.3mf");
    let mut args = base_args(&[
        "--rotate-x",
        "45",
        "--export-stl",
        "--top-shell-layers",
        "0",
        "--export-settings",
    ]);
    args.push(path_arg(&input));
    compare(&root, &args);
}

#[test]
fn swallowed_input_export_3mf_failure_matches_native() {
    let root = case("swallow-3mf-");
    let input = stage(
        &root,
        "3mf-import-attribute-defaults/metadata-after-named-missing.3mf",
    );
    let mut args = base_args(&[
        "--print-sequence",
        "by object",
        "--export-3mf",
        "out/model.3mf",
        "--export-settings",
    ]);
    args.push(path_arg(&input));
    compare(&root, &args);
}

#[test]
fn swallowed_input_export_settings_only_matches_native() {
    let root = case("swallow-settings-only-");
    let input = stage(&root, "wipe-inward/single-wall-no-anchor.3mf");
    let mut args = base_args(&[
        "--filament-colour",
        "#112233;#445566;#778899",
        "--scale",
        "10",
        "--wall-loops",
        "4",
        "--normative-check",
        "--min-save",
        "--export-settings",
    ]);
    args.push(path_arg(&input));
    compare(&root, &args);
}

#[test]
fn swallowed_input_export_slicedata_matches_native() {
    let root = case("swallow-slicedata-");
    let input = stage(&root, "non-symmetric-wedge.stl");
    let mut args = base_args(&[
        "--sparse-infill-density",
        "20%",
        "--wall-loops",
        "1",
        "--export-slicedata",
    ]);
    args.push(path_arg(&input));
    compare(&root, &args);
}

#[test]
fn swallowed_input_load_filament_ids_matches_native() {
    let root = case("swallow-filament-ids-");
    let input = stage(&root, "spiral-vase-object-start-z/a1-single-zhop0.3mf");
    let mut args = base_args(&[
        "--layer-height",
        "0.25",
        "--sparse-infill-density",
        "10%",
        "--slice",
        "2",
        "--scale",
        "0.5",
        "--load-filament-ids",
    ]);
    args.push(path_arg(&input));
    compare(&root, &args);
}

#[test]
fn swallowed_input_skip_objects_matches_native() {
    let root = case("swallow-skip-objects-");
    let input = stage(&root, "cube10.stl");
    let mut args = base_args(&["--export-stl", "--skip-objects"]);
    args.push(path_arg(&input));
    compare(&root, &args);
}
