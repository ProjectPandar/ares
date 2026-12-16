//! CLI scalar legacy spellings accepted by Native after `handle_legacy`
//! (`docs/architecture/cli-read-cli-scalar-legacy.md`).

use std::{fs, process::Command};

use crate::load_settings_cli::{banner_normalized, stages_run};
use crate::runner::stages::{self, Stage};

use super::run_case;

#[test]
fn curr_bed_type_legacy_spelling_matches_native() {
    run_case(
        &["--curr-bed-type=SuperTack Plate"],
        "; curr_bed_type = Supertack Plate",
    );
}

#[test]
fn draft_shield_legacy_spelling_matches_native() {
    run_case(&["--draft-shield=limited"], "; draft_shield = disabled");
}

#[test]
fn enable_arc_fitting_integer_spelling_matches_native() {
    run_case(
        &["--enable-arc-fitting=1"],
        "; enable_arc_fitting = enabled",
    );
}

#[test]
fn enable_power_loss_recovery_integer_spelling_matches_native() {
    run_case(
        &["--enable-power-loss-recovery=1"],
        "; enable_power_loss_recovery = enable",
    );
}

#[test]
fn ensure_vertical_shell_thickness_integer_spelling_matches_native() {
    run_case(
        &["--ensure-vertical-shell-thickness=1"],
        "; ensure_vertical_shell_thickness = ensure_all",
    );
}

#[test]
fn filament_map_mode_legacy_spelling_matches_native() {
    run_case(
        &["--filament-map-mode=Auto"],
        "; filament_map_mode = Auto For Flush",
    );
}

#[test]
fn support_base_pattern_legacy_spelling_matches_native() {
    run_case(
        &["--support-base-pattern=none"],
        "; support_base_pattern = hollow",
    );
}

#[test]
fn support_type_legacy_spelling_matches_native() {
    run_case(&["--support-type=tree"], "; support_type = tree(manual)");
}

#[test]
fn timelapse_type_legacy_spelling_matches_native() {
    run_case(&["--timelapse-type=2"], "; timelapse_type = 0");
}

#[test]
fn wall_direction_legacy_spelling_matches_native() {
    run_case(&["--wall-direction=auto"], "; wall_direction = ccw");
}

#[test]
fn ironing_angle_negative_spelling_matches_native() {
    run_case(&["--ironing-angle=-30"], "; ironing_angle = 0");
}

#[test]
fn tree_support_wall_count_negative_spelling_matches_native() {
    run_case(
        &["--tree-support-wall-count=-1"],
        "; tree_support_wall_count = 0",
    );
}

#[test]
fn enable_arc_fitting_true_spelling_matches_native() {
    run_case(
        &["--enable-arc-fitting=true"],
        "; enable_arc_fitting = enabled",
    );
}

#[test]
fn enable_arc_fitting_false_spelling_matches_native() {
    run_case(
        &["--enable-arc-fitting=false"],
        "; enable_arc_fitting = disabled",
    );
}

#[test]
fn enable_arc_fitting_zero_spelling_matches_native() {
    run_case(
        &["--enable-arc-fitting=0"],
        "; enable_arc_fitting = disabled",
    );
}

#[test]
fn enable_power_loss_recovery_true_spelling_matches_native() {
    run_case(
        &["--enable-power-loss-recovery=true"],
        "; enable_power_loss_recovery = enable",
    );
}

#[test]
fn enable_power_loss_recovery_false_spelling_matches_native() {
    run_case(
        &["--enable-power-loss-recovery=false"],
        "; enable_power_loss_recovery = disable",
    );
}

#[test]
fn enable_power_loss_recovery_zero_spelling_matches_native() {
    run_case(
        &["--enable-power-loss-recovery=0"],
        "; enable_power_loss_recovery = disable",
    );
}

#[test]
fn ensure_vertical_shell_thickness_zero_spelling_matches_native() {
    run_case(
        &["--ensure-vertical-shell-thickness=0"],
        "; ensure_vertical_shell_thickness = ensure_moderate",
    );
}

#[test]
fn support_type_normal_spelling_matches_native() {
    run_case(
        &["--support-type=normal"],
        "; support_type = normal(manual)",
    );
}

#[test]
fn support_type_hybrid_auto_spelling_matches_native() {
    run_case(
        &["--support-type=hybrid(auto)"],
        "; support_type = tree(auto)",
    );
}

macro_rules! pattern_zig_zag_case {
    ($name:ident, $pattern:literal, $footer_key:literal) => {
        #[test]
        fn $name() {
            run_case(
                &[concat!("--", $pattern, "=zig-zag")],
                concat!("; ", $footer_key, " = rectilinear"),
            );
        }
    };
}

pattern_zig_zag_case!(
    sparse_infill_pattern_zig_zag_matches_native,
    "sparse-infill-pattern",
    "sparse_infill_pattern"
);
pattern_zig_zag_case!(
    top_surface_pattern_zig_zag_matches_native,
    "top-surface-pattern",
    "top_surface_pattern"
);
pattern_zig_zag_case!(
    bottom_surface_pattern_zig_zag_matches_native,
    "bottom-surface-pattern",
    "bottom_surface_pattern"
);
pattern_zig_zag_case!(
    internal_solid_infill_pattern_zig_zag_matches_native,
    "internal-solid-infill-pattern",
    "internal_solid_infill_pattern"
);
pattern_zig_zag_case!(
    ironing_pattern_zig_zag_matches_native,
    "ironing-pattern",
    "ironing_pattern"
);
pattern_zig_zag_case!(
    support_ironing_pattern_zig_zag_matches_native,
    "support-ironing-pattern",
    "support_ironing_pattern"
);

#[test]
fn ironing_angle_negative_45_spelling_matches_native() {
    run_case(&["--ironing-angle=-45"], "; ironing_angle = 0");
}

#[test]
fn ironing_angle_negative_fraction_spelling_matches_native() {
    run_case(&["--ironing-angle=-0.5"], "; ironing_angle = 0");
}

#[test]
fn ironing_angle_positive_control_matches_native() {
    run_case(&["--ironing-angle=359"], "; ironing_angle = 359");
}

#[test]
fn tree_support_wall_count_positive_control_matches_native() {
    run_case(
        &["--tree-support-wall-count=2"],
        "; tree_support_wall_count = 2",
    );
}

#[test]
fn initial_layer_print_height_percentage_drop_matches_native() {
    run_case(
        &["--initial-layer-print-height=50%"],
        "; initial_layer_print_height = 0.2",
    );
}

#[test]
fn support_object_xy_distance_percentage_drop_matches_native() {
    run_case(
        &["--support-object-xy-distance=50%"],
        "; support_object_xy_distance = 0.35",
    );
}

#[test]
fn later_cleared_percentage_override_keeps_earlier_scalar_matches_native() {
    run_case(
        &[
            "--initial-layer-print-height=0.25",
            "--initial-layer-print-height=50%",
        ],
        "; initial_layer_print_height = 0.25",
    );
}

#[test]
fn mk4_support_type_legacy_spelling_matches_native() {
    run_mk4_case(&["--support-type=tree"], "; support_type = tree(manual)");
}

#[test]
fn mk4_ironing_angle_negative_spelling_matches_native() {
    run_mk4_case(&["--ironing-angle=-30"], "; ironing_angle = 0");
}

#[test]
fn mk4_enable_arc_fitting_integer_spelling_matches_native() {
    run_mk4_case(
        &["--enable-arc-fitting=1"],
        "; enable_arc_fitting = enabled",
    );
}

#[test]
fn mk4_tree_support_wall_count_negative_spelling_matches_native() {
    run_mk4_case(
        &["--tree-support-wall-count=-1"],
        "; tree_support_wall_count = 0",
    );
}

fn run_mk4_case(extra: &[&str], expected_footer: &str) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix("load-settings-3mf-scalar-legacy-mk4-")
        .tempdir()
        .unwrap()
        .keep();
    let input = crate::runner::repo_root().join("tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
    fs::copy(&input, directory.join("input.3mf")).unwrap();
    stages::run(
        runner.bin(),
        ["--export-3mf", "saved.3mf", "input.3mf"].map(str::to_owned),
        Stage::Export,
        &directory,
    )
    .unwrap();
    let mut native_argv: Vec<&str> = vec!["--slice", "1", "--outputdir", "native-output"];
    native_argv.extend(extra.iter().copied());
    native_argv.push("saved.3mf");
    stages_run(&runner, &directory, &native_argv);
    let native = fs::read(directory.join("native-output/plate_1.gcode")).unwrap();
    assert!(
        native
            .split(|byte| *byte == b'\n')
            .any(|line| line == expected_footer.as_bytes()),
        "Native did not emit {expected_footer:?}; artifacts {}",
        directory.display(),
    );
    let mut ares_argv: Vec<&str> = vec!["--slice", "1", "--outputdir", "ares-output"];
    ares_argv.extend(extra.iter().copied());
    ares_argv.push("saved.3mf");
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&directory)
        .args(&ares_argv)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "ares rejected the Mk4 saved-slice argv {extra:?}:\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
    let ares = fs::read(directory.join("ares-output/plate_1.gcode")).unwrap();
    assert_eq!(
        banner_normalized(&native),
        banner_normalized(&ares),
        "Mk4 saved-slice whole-file divergence for {extra:?}; artifacts {}",
        directory.display(),
    );
}
