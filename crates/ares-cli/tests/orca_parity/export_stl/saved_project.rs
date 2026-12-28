use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{
    compare,
    default_placement::{inventory, report},
};
use crate::{OrcaRunner, case_support::export_3mf::archive_members};

#[path = "saved_project/diagnostics.rs"]
mod diagnostics;
#[path = "saved_project/general_transforms.rs"]
mod general_transforms;
#[path = "saved_project/hole_height.rs"]
mod hole_height;
#[path = "saved_project/multi_instance.rs"]
mod multi_instance;
#[path = "saved_project/multi_object.rs"]
mod multi_object;
#[path = "saved_project/multi_plate.rs"]
mod multi_plate;
#[path = "saved_project/multi_volume.rs"]
mod multi_volume;
#[path = "saved_project/non_part_volumes.rs"]
mod non_part_volumes;
#[path = "saved_project/object_names.rs"]
mod object_names;
#[path = "saved_project/open_fans.rs"]
mod open_fans;
#[path = "saved_project/painted.rs"]
mod painted;
#[path = "saved_project/repair.rs"]
mod repair;
#[path = "saved_project/repetitions.rs"]
mod repetitions;
#[path = "saved_project/slice_selection.rs"]
mod slice_selection;
#[path = "saved_project/split_shells.rs"]
mod split_shells;
#[path = "saved_project/unchanged.rs"]
mod unchanged;
#[path = "saved_project/vertex_order.rs"]
mod vertex_order;

const COMMENT_CONTROL: &[u8] = include_bytes!(
    "../../../../../tests/parity/custom-temperature-command-scan/comment-control.3mf"
);
const RECTILINEAR_GRID_BASE: &[u8] = include_bytes!(
    "../../../../../tests/parity/support-contact-overlap/k1-rectilinear-grid-base.3mf"
);
const LAYER_RANGES_BASELINE: &[u8] =
    include_bytes!("../../../../../tests/parity/object-layer-ranges/baseline.3mf");
const SEAM_REAR_CONTROL: &[u8] =
    include_bytes!("../../../../../tests/parity/seam-rear/control.3mf");
const BAMBU_MODEL_CONFIG: &[u8] =
    include_bytes!("../../../../../tests/parity/three-mf-geometry-import/bambu-model-config.3mf");
const CUBE_CONTROL: &[u8] =
    include_bytes!("../../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
#[test]
fn cli_export_stl_saved_project_instance_translation_matches_native() {
    compare_saved_project(
        "saved-instance-translation",
        COMMENT_CONTROL,
        false,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_instance_translation_matches_native() {
    compare_saved_project(
        "saved-instance-translation",
        COMMENT_CONTROL,
        true,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_volume_translation_matches_native() {
    compare_saved_project(
        "saved-volume-translation",
        RECTILINEAR_GRID_BASE,
        false,
        "obj_1_half.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_volume_translation_matches_native() {
    compare_saved_project(
        "saved-volume-translation",
        RECTILINEAR_GRID_BASE,
        true,
        "obj_1_half.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_boundary_volume_translation_matches_native() {
    compare_saved_project(
        "saved-boundary-volume",
        LAYER_RANGES_BASELINE,
        false,
        "obj_1_boundary.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_boundary_volume_translation_matches_native() {
    compare_saved_project(
        "saved-boundary-volume",
        LAYER_RANGES_BASELINE,
        true,
        "obj_1_boundary.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_overhang_volume_translation_matches_native() {
    compare_saved_project(
        "saved-overhang-volume",
        SEAM_REAR_CONTROL,
        false,
        "obj_1_overhang.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_overhang_volume_translation_matches_native() {
    compare_saved_project(
        "saved-overhang-volume",
        SEAM_REAR_CONTROL,
        true,
        "obj_1_overhang.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_root_mesh_name_fallback_matches_native() {
    compare_saved_project(
        "saved-root-mesh-name",
        BAMBU_MODEL_CONFIG,
        false,
        "obj_1_retained-bambu-object.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_root_mesh_name_fallback_matches_native() {
    compare_saved_project(
        "saved-root-mesh-name",
        BAMBU_MODEL_CONFIG,
        true,
        "obj_1_retained-bambu-object.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_cube_instance_translation_matches_native() {
    compare_saved_project(
        "saved-cube-instance",
        CUBE_CONTROL,
        false,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_cube_instance_translation_matches_native() {
    compare_saved_project(
        "saved-cube-instance",
        CUBE_CONTROL,
        true,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_no_entry_name_fallback_matches_native() {
    compare_saved_project(
        "saved-no-entry-name",
        &without_model_settings_object(BAMBU_MODEL_CONFIG),
        false,
        "obj_1_Object_1.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_no_entry_name_fallback_matches_native() {
    compare_saved_project(
        "saved-no-entry-name",
        &without_model_settings_object(BAMBU_MODEL_CONFIG),
        true,
        "obj_1_Object_1.stl",
    );
}

/// The same saved project with the object entry dropped from
/// `Metadata/model_settings.config`, built in memory from the committed
/// corpus input so no derived archive is committed.
fn without_model_settings_object(input: &[u8]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/model_settings.config" {
            bytes = b"<config></config>".to_vec();
        }
        zip.start_file(&name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn compare_export(runner: &OrcaRunner, args: &[&str], payload: &str, repair: bool) {
    let root = runner.work_dir();
    let export = |side: &str, mut command: Command| {
        let dir = root.join(side);
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::create_dir(dir.join("tmp")).unwrap();
        command.current_dir(&dir).env("TMPDIR", dir.join("tmp"));
        if repair {
            command.arg("--repair");
        }
        let output = command
            .args(args)
            .args(["--outputdir", "out", "../saved.3mf"])
            .output()
            .unwrap();
        fs::write(dir.with_extension("stdout"), output.stdout).unwrap();
        fs::write(dir.with_extension("stderr"), &output.stderr).unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{side}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stderr.is_empty(),
            "{side}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let mut files = vec![Path::new(payload).to_owned()];
        if cfg!(target_os = "linux") {
            files.push("out/result.json".into());
        }
        files.sort();
        assert_eq!(inventory(&dir), files, "{side} files");
        dir
    };
    let mut native = Command::new(runner.bin());
    native.arg("--logfile").arg(root.join("native.log"));
    let expected = export("native", native);
    let actual = export("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
    if cfg!(target_os = "linux") {
        let read = |dir: &Path| report(&fs::read(dir.join("out/result.json")).unwrap());
        assert_eq!(read(&actual), read(&expected));
    }
    let contents = |dir: &Path| {
        let path = dir.join(payload);
        if payload.ends_with(".3mf") {
            archive_members(&path)
        } else {
            vec![(payload.to_owned(), fs::read(path).unwrap())]
        }
    };
    compare(&contents(&expected), &contents(&actual));
}

fn compare_saved_project(label: &str, input: &[u8], plural: bool, expected_name: &str) {
    compare_saved_project_files(label, input, plural, &[expected_name]);
}

fn compare_saved_project_files(label: &str, input: &[u8], plural: bool, expected_names: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    fs::write(runner.work_dir().join("saved.3mf"), input).unwrap();
    compare_prepared_project(&runner, label, plural, false, expected_names);
}

fn compare_prepared_project(
    runner: &OrcaRunner,
    label: &str,
    plural: bool,
    repair: bool,
    expected_names: &[&str],
) {
    let root = runner.work_dir();
    let dir_name = if plural { "plurals" } else { "report/stl" };
    let mut expected: Vec<PathBuf> = expected_names
        .iter()
        .map(|name| Path::new(dir_name).join(name))
        .collect();
    let log = |side: &str| root.join(format!("{label}-{side}.log"));
    let run = |side: &str, mut command: Command| {
        command.arg("--logfile").arg(log(side));
        let dir = root.join(format!("{label}-{side}"));
        fs::create_dir_all(dir.join("tmp")).unwrap();
        command
            .current_dir(&dir)
            .env("TMPDIR", dir.join("tmp"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .arg("--arrange")
            .arg("0");
        if repair {
            command.arg("--repair");
        }
        if plural {
            command.args(["--outputdir", "report", "--export-stls", "plurals"]);
        } else {
            command.args(["--outputdir", "report", "--export-stl"]);
        }
        command.arg("../saved.3mf");
        let (status, stderr) = super::run_process(&mut command, &dir);
        assert_eq!(
            status,
            Some(0),
            "{side}: {}",
            String::from_utf8_lossy(&stderr)
        );
        let files = inventory(&dir);
        (dir, files, stderr)
    };
    let (native, native_files, expected_stderr) = run("native", Command::new(runner.bin()));
    assert_eq!(expected_stderr, b"", "Native stderr");
    if cfg!(target_os = "linux") {
        expected.push("report/result.json".into());
    }
    expected.sort();
    assert_eq!(native_files, expected, "Native inventory");

    let (ares, actual_files, actual_stderr) = run("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(actual_stderr, expected_stderr, "stderr");
    assert_eq!(actual_files, expected, "complete file inventory");
    assert_eq!(vendor_records(&log("ares")), vendor_records(&log("native")));
    for path in &expected {
        let expected = fs::read(native.join(path)).unwrap();
        let actual = fs::read(ares.join(path)).unwrap();
        if path.ends_with("result.json") {
            assert_eq!(report(&actual), report(&expected), "{path:?}");
        } else {
            assert_eq!(actual.len(), expected.len(), "{path:?}");
            assert_eq!(
                actual.iter().zip(&expected).position(|(a, b)| a != b),
                None,
                "first differing byte in {path:?}"
            );
        }
    }
}

// Some geometry fixtures also emit unrelated Native nozzle diagnostics.
fn vendor_records(path: &Path) -> Vec<String> {
    if !path.exists() {
        return Vec::new();
    }
    fs::read_to_string(path)
        .unwrap()
        .split_inclusive('\n')
        .filter(|line| line.starts_with("find_preset_vendor "))
        .map(str::to_owned)
        .collect()
}
