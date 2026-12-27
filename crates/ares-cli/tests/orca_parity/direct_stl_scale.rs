use std::{cmp::Ordering, ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{
    super::{
        cli_no_check::run,
        direct_stl_slice::{inventory, normalized_gcode, normalized_report},
    },
    direct_stl_orient::{FIRST, tetrahedron_stl},
};
use crate::{artifacts, load_settings_cli::preset_files, runner::OrcaRunner};

#[path = "direct_stl_cli_int_lists.rs"]
mod direct_stl_cli_int_lists;
#[path = "direct_stl_cli_readers.rs"]
mod direct_stl_cli_readers;
#[path = "direct_stl_clone_objects.rs"]
mod direct_stl_clone_objects;
#[path = "direct_stl_datadir.rs"]
mod direct_stl_datadir;
#[path = "direct_stl_downward_settings.rs"]
mod direct_stl_downward_settings;
#[path = "direct_stl_fresh_plate_map_mode.rs"]
mod direct_stl_fresh_plate_map_mode;
#[path = "direct_stl_load_filament_ids.rs"]
mod direct_stl_load_filament_ids;
#[path = "direct_stl_mstpp.rs"]
mod direct_stl_mstpp;
#[path = "direct_stl_orient_auto_values.rs"]
mod direct_stl_orient_auto_values;
#[path = "direct_stl_placement_flags.rs"]
mod direct_stl_placement_flags;
#[path = "direct_stl_print_bool_nullable_vectors.rs"]
mod direct_stl_print_bool_nullable_vectors;
#[path = "direct_stl_print_bool_vectors.rs"]
mod direct_stl_print_bool_vectors;
#[path = "direct_stl_print_enum_nullable_vectors.rs"]
mod direct_stl_print_enum_nullable_vectors;
#[path = "direct_stl_print_enum_vectors.rs"]
mod direct_stl_print_enum_vectors;
#[path = "direct_stl_print_float_or_percent_vectors.rs"]
mod direct_stl_print_float_or_percent_vectors;
#[path = "direct_stl_print_float_vectors.rs"]
mod direct_stl_print_float_vectors;
#[path = "direct_stl_print_fop_deserialize.rs"]
mod direct_stl_print_fop_deserialize;
#[path = "direct_stl_print_int_vectors.rs"]
mod direct_stl_print_int_vectors;
#[path = "direct_stl_print_nil_values.rs"]
mod direct_stl_print_nil_values;
#[path = "direct_stl_print_option_routes.rs"]
mod direct_stl_print_option_routes;
#[path = "direct_stl_print_options.rs"]
mod direct_stl_print_options;
#[path = "direct_stl_print_options_report.rs"]
mod direct_stl_print_options_report;
#[path = "direct_stl_print_options_support.rs"]
mod direct_stl_print_options_support;
#[path = "direct_stl_print_percent_vectors.rs"]
mod direct_stl_print_percent_vectors;
#[path = "direct_stl_print_point_vectors.rs"]
mod direct_stl_print_point_vectors;
#[path = "direct_stl_print_points_groups.rs"]
mod direct_stl_print_points_groups;
#[path = "direct_stl_print_points_vectors.rs"]
mod direct_stl_print_points_vectors;
#[path = "direct_stl_print_scalar_bools.rs"]
mod direct_stl_print_scalar_bools;
#[path = "direct_stl_print_scalar_float_or_percents.rs"]
mod direct_stl_print_scalar_float_or_percents;
#[path = "direct_stl_print_scalar_floats.rs"]
mod direct_stl_print_scalar_floats;
#[path = "direct_stl_print_scalar_ints.rs"]
mod direct_stl_print_scalar_ints;
#[path = "direct_stl_print_scalar_percents.rs"]
mod direct_stl_print_scalar_percents;
#[path = "direct_stl_print_scalar_points.rs"]
mod direct_stl_print_scalar_points;
#[path = "direct_stl_print_scalar_strings.rs"]
mod direct_stl_print_scalar_strings;
#[path = "direct_stl_print_strings.rs"]
mod direct_stl_print_strings;
#[path = "direct_stl_print_vectors.rs"]
mod direct_stl_print_vectors;
#[path = "direct_stl_repeated_load_filaments.rs"]
mod direct_stl_repeated_load_filaments;
#[path = "direct_stl_repeated_refresh_target_lists.rs"]
mod direct_stl_repeated_refresh_target_lists;
#[path = "direct_stl_rotation.rs"]
mod direct_stl_rotation;
#[path = "direct_stl_skip_objects.rs"]
mod direct_stl_skip_objects;
#[path = "filament_dev_options.rs"]
mod filament_dev_options;

const ORIENT: &[&str] = &["--orient", "1"];

enum NativeDifference {
    Height(Ordering),
    Gcode,
}

#[test]
fn omitted_scale_keeps_the_imported_pose_like_native() {
    compare("omitted", &[], None);
}

#[test]
fn unit_scale_keeps_the_imported_pose_like_native() {
    compare(
        "unit",
        &["--scale", "1"],
        Some((&[], NativeDifference::Height(Ordering::Equal))),
    );
}

#[test]
fn nonunit_scale_changes_the_printed_height_like_native() {
    compare(
        "nonunit",
        &["--scale", "1.5"],
        Some((&[], NativeDifference::Height(Ordering::Greater))),
    );
}

#[test]
fn orient_alone_changes_the_pose_like_native() {
    compare(
        "orient-only",
        ORIENT,
        Some((&[], NativeDifference::Height(Ordering::Less))),
    );
}

#[test]
fn scales_the_volume_before_auto_orient_like_native() {
    compare(
        "scale-orient",
        &["--scale", "1.5", "--orient", "1"],
        Some((ORIENT, NativeDifference::Height(Ordering::Greater))),
    );
}

fn compare(case: &str, transforms: &[&str], control: Option<(&[&str], NativeDifference)>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("direct-stl-transform-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let arguments = fixture_arguments(&root, "0");
    let argv = arguments(transforms);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let (native_report, native_gcode) = slice(runner.bin(), &root, "native", &argv);
    if let Some((flags, expected)) = control {
        let (report, gcode) = slice(runner.bin(), &root, "native-control", &arguments(flags));
        if let NativeDifference::Height(order) = expected {
            assert_eq!(
                last_layer_z(&native_gcode).total_cmp(&last_layer_z(&gcode)),
                order,
                "Native final printed height compared to control at {root:?}"
            );
        }
        let same = matches!(expected, NativeDifference::Height(Ordering::Equal));
        assert_eq!(native_gcode == gcode, same, "{root:?}");
        if same {
            assert_eq!(native_report, report, "Native control report at {root:?}");
        }
    }

    let (ares_report, ares_gcode) =
        slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares_report, native_report, "normalized report at {root:?}");
    assert!(
        ares_gcode == native_gcode,
        "complete ordered G-code differs at {root:?}"
    );
}

fn fixture_inputs(root: &Path) -> (String, String, std::path::PathBuf) {
    let presets = preset_files(root, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut machine: Value = serde_json::from_slice(&fs::read(&presets[0]).unwrap()).unwrap();
    machine["printable_area"] = json!(["-110x-110", "110x-110", "110x110", "-110x110"]);
    fs::write(&presets[0], serde_json::to_vec_pretty(&machine).unwrap()).unwrap();
    let mut process: Value = serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["brim_type"] = json!("no_brim");
    process["brim_width"] = json!("0");
    fs::write(&presets[1], serde_json::to_vec_pretty(&process).unwrap()).unwrap();
    let input = root.join("first.stl");
    fs::write(&input, tetrahedron_stl(FIRST)).unwrap();

    (presets[..2].join(";"), presets[2].clone(), input)
}

fn fixture_arguments(root: &Path, arrange: &str) -> impl Fn(&[&str]) -> Vec<OsString> + use<> {
    let (settings, filament, input) = fixture_inputs(root);
    let arrange = arrange.to_owned();
    move |transforms: &[&str]| {
        [
            "--slice",
            "0",
            "--arrange",
            &arrange,
            "--outputdir",
            "out",
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
        ]
        .into_iter()
        .chain(transforms.iter().copied())
        .map(OsString::from)
        .chain([input.as_os_str().to_owned()])
        .collect::<Vec<_>>()
    }
}

fn slice(bin: &Path, root: &Path, engine: &str, argv: &[OsString]) -> (Value, Vec<u8>) {
    let output = run(bin, root, engine, argv);
    let out = root.join(engine).join("cwd/out");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{engine} slice at {out:?}: {}",
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .next()
            .unwrap_or_default(),
    );
    assert_eq!(inventory(&out), ["plate_1.gcode", "result.json"], "{out:?}");
    let report = normalized_report(&out);
    assert_eq!(report["return_code"], 0, "{out:?}");
    (report, normalized_gcode(&out.join("plate_1.gcode")))
}

fn last_layer_z(gcode: &[u8]) -> f64 {
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(";Z:"))
        .unwrap()
        .parse()
        .unwrap()
}
