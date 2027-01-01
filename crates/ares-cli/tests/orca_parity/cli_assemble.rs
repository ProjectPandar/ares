#![cfg(target_os = "linux")]

#[path = "cli_several_actions.rs"]
mod cli_several_actions;

#[path = "cli_assemble/amf_export.rs"]
mod amf_export;
#[path = "cli_assemble/amf_info.rs"]
mod amf_info;
#[path = "cli_assemble/archive_details.rs"]
mod archive_details;
#[path = "cli_assemble/assemble_arrange_plate.rs"]
mod assemble_arrange_plate;
#[path = "cli_assemble/assemble_drc_export.rs"]
mod assemble_drc_export;
#[path = "cli_assemble/assemble_ground_stl.rs"]
mod assemble_ground_stl;
#[path = "cli_assemble/assemble_info_source.rs"]
mod assemble_info_source;
#[path = "cli_assemble/direct_model_export.rs"]
mod direct_model_export;
#[path = "cli_assemble/export_3mf_assemble.rs"]
mod export_3mf_assemble;
#[path = "cli_assemble/export_3mf_list.rs"]
mod export_3mf_list;
#[path = "cli_assemble/fixture.rs"]
mod fixture;
#[path = "cli_assemble/ground_point_miss.rs"]
mod ground_point_miss;
#[path = "cli_assemble/json_order.rs"]
mod json_order;
#[path = "cli_assemble/json_stream.rs"]
mod json_stream;
#[path = "cli_assemble/list_arrange.rs"]
mod list_arrange;
#[path = "cli_assemble/list_calibration.rs"]
mod list_calibration;
#[path = "cli_assemble/list_diagnostics.rs"]
mod list_diagnostics;
#[path = "cli_assemble/list_fixed_tower.rs"]
mod list_fixed_tower;
#[path = "cli_assemble/list_grouped_params.rs"]
mod list_grouped_params;
#[path = "cli_assemble/list_height_ranges.rs"]
mod list_height_ranges;
#[path = "cli_assemble/list_multiplate.rs"]
mod list_multiplate;
#[path = "cli_assemble/list_object_ids.rs"]
mod list_object_ids;
#[path = "cli_assemble/list_object_params.rs"]
mod list_object_params;
#[path = "cli_assemble/list_overflow.rs"]
mod list_overflow;
#[path = "cli_assemble/list_plate_params.rs"]
mod list_plate_params;
#[path = "cli_assemble/locked_plates.rs"]
mod locked_plates;
#[path = "cli_assemble/locked_plates_part_c.rs"]
mod locked_plates_part_c;
#[path = "cli_assemble/mesh_stat_export.rs"]
mod mesh_stat_export;
#[path = "cli_assemble/mixed_info.rs"]
mod mixed_info;
#[path = "cli_assemble/mixed_info_transforms.rs"]
mod mixed_info_transforms;
#[path = "cli_assemble/multifilament_export.rs"]
mod multifilament_export;
#[path = "cli_assemble/ordinary_arrange_modifiers.rs"]
mod ordinary_arrange_modifiers;
#[path = "cli_assemble/orient_candidate_order.rs"]
mod orient_candidate_order;
#[path = "cli_assemble/orient_export.rs"]
mod orient_export;
#[path = "cli_assemble/orient_marks.rs"]
mod orient_marks;
#[path = "cli_assemble/out_of_range_export.rs"]
mod out_of_range_export;
#[path = "cli_assemble/plate_settings_export.rs"]
mod plate_settings_export;
#[path = "cli_assemble/repair_order.rs"]
mod repair_order;
#[path = "cli_assemble/route_actions.rs"]
mod route_actions;
#[path = "cli_assemble/route_harness.rs"]
mod route_harness;
#[path = "cli_assemble/saved_assemble.rs"]
mod saved_assemble;
#[path = "cli_assemble/saved_metadata_and_provenance.rs"]
mod saved_metadata_and_provenance;
#[path = "cli_assemble/saved_transform.rs"]
mod saved_transform;
#[path = "cli_assemble/saved_without_arrange.rs"]
mod saved_without_arrange;
#[path = "cli_assemble/scene_shared_mesh.rs"]
mod scene_shared_mesh;
#[path = "cli_assemble/shared_mesh.rs"]
mod shared_mesh;
#[path = "cli_assemble/shared_mesh_routes.rs"]
mod shared_mesh_routes;
#[path = "cli_assemble/transforms_and_repetitions.rs"]
mod transforms_and_repetitions;
#[path = "cli_assemble/unit_conversion.rs"]
mod unit_conversion;
#[path = "cli_assemble/uptodate_export.rs"]
mod uptodate_export;
#[path = "cli_assemble/uptodate_logs.rs"]
mod uptodate_logs;

use crate::runner::native_command::Command;
use std::process::Output;
use std::{fs, path::Path};

use super::direct_stl_slice::{normalized_gcode, square_stl};
use crate::{artifacts, load_settings_cli::preset_files, runner::OrcaRunner};
use serde_json::{Value, json};

fn native(runner: &OrcaRunner, root: &Path, args: &[&str]) -> Output {
    fs::create_dir(root.join("native")).unwrap();
    let mut command = crate::runner::native_command::Command::new(runner.bin());
    command
        .current_dir(root)
        .args(["--outputdir", "native", "--slice", "0"])
        .args(args);
    let result = run_maybe_native(&mut command, root, "native");
    fs::write(root.join("native.stdout"), &result.stdout).unwrap();
    fs::write(root.join("native.stderr"), &result.stderr).unwrap();
    result
}

fn run_maybe_native(command: &mut Command, root: &Path, label: &str) -> Output {
    if crate::runner::native_command::is_native(Path::new(command.get_program())) {
        let capture = root.with_file_name(format!(
            "{}.{label}.oracle",
            root.file_name().unwrap().to_string_lossy()
        ));
        crate::runner::native_command::run(command.as_std_mut(), &capture)
    } else {
        command.output().unwrap()
    }
}

fn ares(root: &Path, output: &str, args: &[&str]) -> Output {
    let result = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(root)
        .args(["slice", "-o", output])
        .args(args)
        .output()
        .unwrap();
    fs::write(root.join(format!("{output}.stdout")), &result.stdout).unwrap();
    fs::write(root.join(format!("{output}.stderr")), &result.stderr).unwrap();
    result
}

fn success(output: Output, root: &Path) {
    assert!(
        output.status.success(),
        "{}: {:?}\n{}\n{}",
        root.display(),
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

fn case(name: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("assembly-{name}-"))
        .tempdir()
        .unwrap()
        .keep()
}

fn presets(root: &Path, vendor: &str, printer: &str) -> (String, String) {
    let paths = preset_files(root, vendor, printer);
    (paths[..2].join(";"), paths[2].clone())
}

fn compare_geometry(root: &Path, (native_plate, ares_output): (u32, &str)) {
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();
    let native = fixture::outer_wall_extents(&read(&format!("native/plate_{native_plate}.gcode")));
    let actual = fixture::outer_wall_extents(&read(ares_output));
    assert!(!native.is_empty(), "no outer walls at {}", root.display());
    assert_eq!(
        actual,
        native,
        "outer wall extents per layer at {}",
        root.display()
    );
}

#[test]
fn cli_assemble_preserves_two_stl_volume_placements() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case("stl");
    let (settings, filament) = presets(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    fs::write(root.join("post.stl"), fixture::stl(40.0, 45.0)).unwrap();
    fs::write(root.join("side.stl"), fixture::stl(58.0, 50.0)).unwrap();
    let args = [
        "--assemble",
        "--arrange",
        "0",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
        "--load-filament-ids",
        "1,1",
        "post.stl",
        "side.stl",
    ];
    success(native(&runner, &root, &args), &root);
    success(ares(&root, "ares.gcode", &args), &root);
    compare_geometry(&root, (1, "ares.gcode"));
}

#[test]
fn cli_assemble_arranges_two_stl_parts_as_one_object() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("assembly-arrange-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (settings, filament) = presets(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    fs::write(root.join("post.stl"), square_stl([310.0, 320.0], 8.0, 2.0)).unwrap();
    fs::write(root.join("side.stl"), square_stl([332.0, 327.0], 12.0, 3.0)).unwrap();
    let run = |mut command: Command, arrange: &str, dest: &str| {
        fs::create_dir(root.join(dest)).unwrap();
        command.current_dir(&root).args([
            "--assemble",
            "--arrange",
            arrange,
            "--slice",
            "0",
            "--outputdir",
            dest,
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
            "post.stl",
            "side.stl",
        ]);
        let result = run_maybe_native(&mut command, &root, dest);
        fs::write(root.join(dest).join("stdout"), &result.stdout).unwrap();
        fs::write(root.join(dest).join("stderr"), &result.stderr).unwrap();
        fs::write(
            root.join(dest).join("exit"),
            format!("{:?}\n", result.status.code()),
        )
        .unwrap();
        result
    };
    let fixed = run(Command::new(runner.bin()), "0", "fixed");
    assert_eq!(fixed.status.code(), Some(206), "{root:?}");
    assert!(!root.join("fixed/plate_1.gcode").exists(), "{root:?}");

    let native = root.join("native/plate_1.gcode");
    success(run(Command::new(runner.bin()), "1", "native"), &root);
    let gcode = fs::read_to_string(&native).unwrap();
    let identities = gcode
        .lines()
        .filter_map(|line| line.strip_prefix("; printing object "))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(identities.len(), 1, "{root:?}: {identities:?}");
    let walls = fixture::outer_wall_extents(&gcode);
    let Some([first, second]) = walls.first().map(Vec::as_slice) else {
        panic!("expected two extruding outer walls on the first layer at {root:?}");
    };
    for bounds in [first, second] {
        assert!(
            bounds.iter().all(|v| (0..=220_000).contains(v)),
            "{root:?}: {bounds:?}"
        );
    }
    // The arranger can rotate the entire assembly. The 4 mm edge difference
    // projects to 4..4√2 mm, and the (24, 9) mm center spacing is invariant.
    for axis in 0..2 {
        let span = |b: &[i32; 4]| b[axis + 2] - b[axis];
        assert!(
            (3998..=5659).contains(&(span(first) - span(second)).abs()),
            "{root:?}: {first:?}, {second:?}"
        );
    }
    let [dx, dy] = [0, 1].map(|axis| {
        let center = |b: &[i32; 4]| f64::from(b[axis] + b[axis + 2]) / 2000.0;
        center(first) - center(second)
    });
    assert!(
        (dx.hypot(dy) - 24.0_f64.hypot(9.0)).abs() <= 0.01,
        "{root:?}: {first:?}, {second:?}"
    );

    let mut command = Command::new(env!("CARGO_BIN_EXE_ares"));
    command.arg("slice");
    success(run(command, "1", "ares"), &root);
    assert!(
        normalized_gcode(&root.join("ares/plate_1.gcode")) == normalized_gcode(&native),
        "G-code differs at {root:?}"
    );
}
#[test]
fn cli_assemble_keeps_component_transforms_not_build_transforms() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case("project");
    let (settings, filament) = presets(&root, "BBL", "Bambu Lab A1 0.4 nozzle");
    fixture::project(&root.join("parts.3mf"));
    let args = [
        "--assemble",
        "--arrange",
        "0",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
        "parts.3mf",
    ];
    success(native(&runner, &root, &args), &root);
    success(ares(&root, "ares.gcode", &args), &root);
    compare_geometry(&root, (1, "ares.gcode"));
}
#[test]
fn cli_assemble_list_groups_and_translates_independently_on_each_plate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case("plates");
    let (settings, filament) = presets(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    fs::write(root.join("post.stl"), fixture::stl(40.0, 45.0)).unwrap();
    fs::write(root.join("side.stl"), fixture::stl(60.0, 55.0)).unwrap();
    let plate = |name, x, y| {
        json!({"plate_name":name,"need_arrange":false,"objects":[
            {"path":"post.stl","count":2,"filaments":[1],"assemble_index":[7],"pos_x":[x, 10.0],"pos_y":[y, 0.0],"pos_z":[0.0, 0.0]},
            {"path":"side.stl","count":1,"filaments":[1],"assemble_index":[7],"pos_x":[x],"pos_y":[y]}
        ]})
    };
    fs::write(
        root.join("list.json"),
        serde_json::to_vec(
            &json!({"plates":[plate("first", 4.0, 5.0),plate("second", 17.0, 19.0)]}),
        )
        .unwrap(),
    )
    .unwrap();
    let args = [
        "--load-assemble-list",
        "list.json",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
    ];
    success(native(&runner, &root, &args), &root);
    for (plate, output) in [(1, "one.gcode"), (2, "two.gcode")] {
        let mut args = args.to_vec();
        let plate_arg = plate.to_string();
        args.extend(["--plate", &plate_arg]);
        success(ares(&root, output, &args), &root);
        compare_geometry(&root, (plate, output));
    }
}
#[test]
fn cli_assemble_rejects_native_invalid_requests() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let empty = &["--assemble"][..];
    let conflict = &["--load-assemble-list", "list.json", "--assemble"][..];
    let malformed = &["--load-assemble-list", "list.json"][..];
    let missing = &["--load-assemble-list", "missing.json"][..];
    for (name, args, code) in [
        ("empty", empty, -2),
        ("conflict", conflict, -2),
        ("malformed", malformed, -5),
        ("missing", missing, -3),
    ] {
        let root = case(name);
        fs::write(root.join("list.json"), b"{\"plates\":[]}").unwrap();
        let oracle = native(&runner, &root, args);
        assert_eq!(oracle.status.code(), Some(256 + code), "{root:?}");
        let actual = ares(&root, "ares.gcode", args);
        assert_eq!(
            actual.status.code(),
            oracle.status.code(),
            "{root:?}: {}",
            String::from_utf8_lossy(&actual.stderr)
        );
        let result =
            |path| serde_json::from_slice::<Value>(&fs::read(root.join(path)).unwrap()).unwrap();
        let (expected, actual) = (result("native/result.json"), result("result.json"));
        for key in ["return_code", "error_string", "plate_index"] {
            assert_eq!(actual[key], expected[key], "{key} at {root:?}");
        }
        assert!(!root.join("ares.gcode").exists());
    }
}
