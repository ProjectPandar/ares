//! ARD-0134: CLI filament colours without a project palette and `--uptodate`.
#![cfg(target_os = "linux")]

use super::argv_case_support::{base_args, case, compare, stage};

fn rel(path: &std::path::Path) -> String {
    path.display().to_string()
}

#[test]
fn single_colour_on_stls_keeps_default_flush_matrix() {
    let root = case("colour-stl-matrix-");
    let first = stage(&root, "sweep-parity/magnetox_model.stl");
    let second = stage(&root, "convert-unit-inputs/inch.stl");
    let mut args = base_args(&[
        "--filament-colour",
        "red",
        "--mtcpp",
        "100000",
        "--allow-newer-file",
        "--min-save",
        "--top-shell-layers",
        "3",
        "--export-settings",
        "out/settings.json",
    ]);
    args.extend([rel(&first), rel(&second)]);
    compare(&root, &args);
}

#[test]
fn colour_before_export_settings_matches_native() {
    let root = case("colour-settings-");
    let input = stage(&root, "cli-info/cube10-degenerate.stl");
    let mut args = base_args(&[
        "--layer-height",
        "0.25",
        "--filament-colour",
        "red",
        "--export-settings",
        "out/settings.json",
        "--min-save",
    ]);
    args.push(rel(&input));
    compare(&root, &args);
}

#[test]
fn multiple_colours_on_saved_project_matches_native() {
    let root = case("colour-multi-3mf-");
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
    args.push(rel(&input));
    compare(&root, &args);
}

#[test]
fn multiple_colours_with_loaded_process_matches_native() {
    let root = case("colour-multi-process-");
    let input = stage(&root, "counterbore-n-split/n-split.stl");
    let process = stage(&root, "direct-stl-process-compatibility/process.json");
    let mut args = base_args(&[
        "--filament-colour",
        "#FF0000;#00FF00",
        "--wall-loops",
        "1",
        "--load-settings",
        &rel(&process),
        "--rotate",
        "45",
        "--slice",
        "1",
        "--rotate-x",
        "90",
    ]);
    args.push(rel(&input));
    compare(&root, &args);
}

#[test]
fn uptodate_on_stl_empties_self_index() {
    let root = case("colour-uptodate-");
    let input = stage(&root, "convert-unit-inputs/inch.stl");
    let mut args = base_args(&[
        "--no-check",
        "--ensure-on-bed=1",
        "--export-settings",
        "settings.json",
        "--uptodate",
        "--sparse-infill-density",
        "15%",
        "--layer-height",
        "0.1",
    ]);
    args.push(rel(&input));
    compare(&root, &args);
}
