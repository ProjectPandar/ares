use std::{fs, path::Path};

use super::super::super::OrcaRunner;
use super::super::plain_multi_support::{zip_members, zip_write};
use super::{compare_3mf_export, run_side};
use crate::{
    case_support::export_3mf_sliced::comparator, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::repo_root,
};

#[test]
fn enable_timelapse_export_routes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("enable-timelapse-exports");
    let repo = repo_root();
    let saved = fs::read(repo.join("tests/parity/export-stl-saved-project/saved.3mf")).unwrap();
    let cube = fs::read(repo.join("tests/parity/cube10.stl")).unwrap();
    compare_3mf_export(
        &root,
        &runner,
        "saved-3mf",
        &["--enable-timelapse"],
        &[("saved.3mf", &saved)],
    );
    compare_3mf_export(
        &root,
        &runner,
        "stl-3mf",
        &["--enable-timelapse"],
        &[("cube10.stl", &cube)],
    );

    let presets_dir = repo.join("tests/parity/cli-explicit-machine-limits");
    let settings = format!(
        "{};{}",
        presets_dir.join("machine.json").display(),
        presets_dir.join("process.json").display()
    );
    let filament = presets_dir.join("filament.json").display().to_string();

    // Smooth timelapse + single mapped filament on a saved BBL 3MF
    // (`OrcaSlicer.cpp:1593-1595,2532-2533,4305-4320`): keeps `enable_prime_tower=1`
    // only when `--enable-timelapse` reaches `CliUnsliced3mf`.
    compare_3mf_export(
        &root,
        &runner,
        "saved-smooth-timelapse-mapped",
        &[
            "--enable-timelapse",
            "--timelapse-type=1",
            "--enable-prime-tower=1",
            "--load-filaments",
            &filament,
        ],
        &[("saved.3mf", &saved)],
    );

    // Smooth timelapse + prime tower on single-filament STL --slice 0 --export-3mf
    // (OrcaSlicer.cpp:1593-1595,4305-4320): keeps the prime tower and matches Native.
    let argv: Vec<String> = [
        "--debug",
        "0",
        "--enable-timelapse",
        "--timelapse-type=1",
        "--enable-prime-tower=1",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
        "--slice",
        "0",
        "--export-3mf",
        "out.3mf",
        "--outputdir",
        "out",
        "cube10.stl",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let base = root.join("stl-smooth-timelapse-slice0");
    let files: &[(&str, &[u8])] = &[("cube10.stl", &cube)];
    let (native, native_dir) = run_side(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native smooth timelapse: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares smooth timelapse: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_ordered_bytes_generator_only(
        &fs::read(native_dir.join("out/plate_1.gcode")).unwrap(),
        &fs::read(ares_dir.join("out/plate_1.gcode")).unwrap(),
    )
    .unwrap();
    let mut native_members = comparator::read_members(&native_dir.join("out/out.3mf"));
    let mut ares_members = comparator::read_members(&ares_dir.join("out/out.3mf"));
    #[cfg(target_os = "linux")]
    {
        comparator::exclude_wipe_tower_bbox(&mut native_members);
        comparator::exclude_wipe_tower_bbox(&mut ares_members);
    }
    comparator::compare_members(native_members, ares_members);

    for (case, extra, files, expected_file) in [
        (
            "stl-export-stl",
            &["--enable-timelapse", "--outputdir", "out", "--export-stl"][..],
            &[("cube10.stl", cube.as_slice())][..],
            "out/stl/obj_1_cube10.stl",
        ),
        (
            "stl-export-stls",
            &[
                "--enable-timelapse",
                "--outputdir",
                "out",
                "--export-stls",
                "out/meshes",
            ][..],
            &[("cube10.stl", cube.as_slice())][..],
            "out/meshes/obj_1_cube10.stl",
        ),
        (
            "saved-export-stl",
            &["--enable-timelapse", "--outputdir", "out", "--export-stl"][..],
            &[("saved.3mf", saved.as_slice())][..],
            "out/stl/obj_1_cube10.stl",
        ),
        (
            "saved-export-settings",
            &[
                "--enable-timelapse",
                "--outputdir",
                "out",
                "--export-settings",
                "out/settings.json",
            ][..],
            &[("saved.3mf", saved.as_slice())][..],
            "out/settings.json",
        ),
    ] {
        let argv: Vec<String> = extra
            .iter()
            .copied()
            .chain(files.iter().map(|(name, _)| *name))
            .map(str::to_owned)
            .collect();
        let base = root.join(case);
        let (native, native_dir) = run_side(&base, "native", runner.bin(), &argv, files);
        let (ares, ares_dir) = run_side(
            &base,
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &argv,
            files,
        );
        assert_eq!(native.status.code(), Some(0), "Native {case}");
        assert_eq!(ares.status.code(), Some(0), "Ares {case}");
        assert_eq!(
            fs::read(ares_dir.join(expected_file)).unwrap(),
            fs::read(native_dir.join(expected_file)).unwrap(),
            "{case}: {expected_file}"
        );
    }
}

/// `GCode.cpp:1521-1538` leaves `gcode_last_pos` default-constructed before scanning
/// `change_filament_gcode`; X2D's `G1 Y256 F18000` omits `X`, so Native reads stack
/// garbage. Initializing `X0` (and keeping `change_filament_gcode` in the machine
/// dirty list so `--uptodate` refreshes every other setting) proves 0-diff plate-2
/// parity in both `official` and `seeded` lanes.
#[test]
fn uptodate_print_bed_two_plates_plate_2_with_explicit_x_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source =
        fs::read(repo_root().join("tests/parity/validation/print-bed-two-plates.3mf")).unwrap();
    let mut members = zip_members(&source);
    let mut patched = false;
    for (name, bytes) in &mut members {
        if name == "Metadata/project_settings.config" {
            let mut config: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            let gcode = config["change_filament_gcode"]
                .as_str()
                .expect("change_filament_gcode string");
            assert!(gcode.contains("G1 Y256 F18000"));
            config["change_filament_gcode"] =
                serde_json::Value::String(gcode.replace("G1 Y256 F18000", "G1 X0 Y256 F18000"));
            let dirty = config
                .as_object_mut()
                .unwrap()
                .entry("different_settings_to_system")
                .or_insert_with(|| serde_json::json!(["", "", "", ""]));
            let slots = dirty.as_array_mut().unwrap();
            if let Some(last) = slots.last_mut() {
                *last = serde_json::Value::String("change_filament_gcode".to_owned());
            }
            *bytes = serde_json::to_vec(&config).unwrap();
            patched = true;
        }
    }
    assert!(patched, "missing Metadata/project_settings.config");
    let fixture = zip_write(&members);
    let base = runner.work_dir().join("uptodate-two-plates-p2-explicit-x");
    let argv: Vec<String> = [
        "--debug",
        "0",
        "--uptodate",
        "--slice",
        "2",
        "--outputdir",
        "out",
        "two-plates.3mf",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let files: &[(&str, &[u8])] = &[("two-plates.3mf", &fixture)];
    let (native, native_dir) = run_side(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("out/result.json")).unwrap()),
        "result.json differs"
    );
    compare_ordered_bytes_generator_only(
        &fs::read(native_dir.join("out/plate_2.gcode")).unwrap(),
        &fs::read(ares_dir.join("out/plate_2.gcode")).unwrap(),
    )
    .unwrap();
}
