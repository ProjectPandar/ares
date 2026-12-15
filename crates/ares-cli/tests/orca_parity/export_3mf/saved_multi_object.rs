use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, presets::VendorProfiles, runner::repo_root};

const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const EXTRUDER_ONE: &str = "key=\"extruder\" value=\"1\"";
const ARGV: [&str; 5] = ["--arrange", "0", "--export-3mf", "export.3mf", "input.3mf"];

#[test]
fn saved_export_preserves_disabled_auto_drop_on_two_aligned_objects() {
    check_disabled_auto_drop("align-z-two-objects");
}

#[test]
fn saved_export_preserves_disabled_auto_drop_on_three_distributed_objects() {
    check_disabled_auto_drop("align-centerz-distributez-three-objects");
}

fn check_disabled_auto_drop(stem: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let path = repo_root().join(format!("tests/parity/planar-cut/{stem}.3mf"));
    let input = fs::read(path).unwrap();
    // Keep the original objects and build items while selecting one nozzle.
    let edited = rewrite_project(&input, |name, text| {
        if name != "Metadata/project_settings.config" {
            return text.to_owned();
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        let diameters = settings["nozzle_diameter"].as_array_mut().unwrap();
        assert_eq!(diameters.len(), 4);
        diameters.truncate(1);
        serde_json::to_string(&settings).unwrap()
    });
    check(&runner, &runner.work_dir().join(stem), &edited);
}

#[test]
fn unsliced_saved_two_object_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let generated = generated(
        &runner,
        &root.join("source-two"),
        &["cube10.stl", "tetra.stl"],
    );
    let input = with_extruder(&generated, 2);
    check(&runner, &root.join("two"), &input);
}

#[test]
fn unsliced_saved_one_object_extruder_two_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let generated = generated(&runner, &root.join("source-one"), &["cube10.stl"]);
    let input = with_extruder(&generated, 1);
    check(&runner, &root.join("one"), &input);
}

/// Generate a saved project with live Native from shaped system presets and
/// tracked STLs, the same generation the sliced-export tests use
/// (`write_saved_input`), extended to two distinct meshes and two filaments.
fn generated(runner: &OrcaRunner, dir: &Path, stls: &[&str]) -> Vec<u8> {
    fs::create_dir_all(dir).unwrap();
    write_presets(dir);
    for stl in stls {
        let source = if *stl == "cube10.stl" {
            "tests/parity/cube10.stl"
        } else {
            "tests/parity/irregular-tetrahedron.stl"
        };
        fs::copy(repo_root().join(source), dir.join(stl)).unwrap();
    }
    let mut args = vec![
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "filament.json;filament.json",
        "--export-3mf",
        "saved.3mf",
    ];
    args.extend(stls.iter().copied());
    let result = std::process::Command::new(runner.bin())
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(&args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "Native generation failed in {dir:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::read(dir.join("saved.3mf")).unwrap()
}

fn write_presets(dir: &Path) {
    let printer = "Bambu Lab X1 Carbon 0.4 nozzle";
    let profiles =
        VendorProfiles::load(&repo_root().join("OrcaSlicer/resources/profiles"), "BBL").unwrap();
    let process = profiles.compatible_process(printer).unwrap();
    let filament = profiles.compatible_filament(printer).unwrap();
    for (kind, mut fields) in [
        ("machine", profiles.machine(printer).unwrap()),
        ("process", profiles.process(&process).unwrap()),
        ("filament", profiles.filament(&filament).unwrap()),
    ] {
        fields.extend([
            ("type".into(), json!(kind)),
            ("from".into(), json!("system")),
            ("instantiation".into(), json!("true")),
        ]);
        fs::write(
            dir.join(format!("{kind}.json")),
            serde_json::to_vec(&Value::Object(fields)).unwrap(),
        )
        .unwrap();
    }
}

/// Rewrite the object extruder metadata of the `occurrence`-th object (one-based)
/// to filament 2, the shape a GUI save writes for a second-object assignment.
fn with_extruder(input: &[u8], occurrence: usize) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let mut rewritten = false;
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == MODEL_SETTINGS {
            let text = String::from_utf8(bytes).unwrap();
            let mut parts = text.splitn(occurrence + 1, EXTRUDER_ONE);
            let head = parts.next().unwrap_or_default();
            let rest: Vec<&str> = parts.collect();
            assert_eq!(rest.len(), occurrence, "extruder metadata count");
            let text = format!(
                "{}key=\"extruder\" value=\"2\"{}",
                head,
                rest.join(EXTRUDER_ONE)
            );
            rewritten = true;
            bytes = text.into_bytes();
        }
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    assert!(rewritten, "saved extruder metadata not rewritten");
    archive.finish().unwrap().into_inner()
}

pub(super) fn check(runner: &OrcaRunner, root: &Path, input: &[u8]) {
    check_export(runner, root, input, false);
}

pub(super) fn check_export(runner: &OrcaRunner, root: &Path, input: &[u8], repair: bool) {
    let input_path: PathBuf = root.join("input.3mf");
    fs::create_dir_all(root).unwrap();
    fs::write(&input_path, input).unwrap();

    // bbs_3mf.cpp:6218,8306: object records are pointer-ordered in Native, so
    // compare_archive_members matches them unordered; every other member,
    // member order included, is compared byte for byte.
    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(&input_path, cwd.join("input.3mf")).unwrap();
        let result = std::process::Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(repair.then_some("--repair"))
            .args(ARGV)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{bin:?} failed in {cwd:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&cwd.join("export.3mf"))
    };

    let native = sorted_object_block(export(runner.bin(), "native"));
    let ares = sorted_object_block(export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares"));
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

/// Split object members are written by a parallel loop upstream
/// (`bbs_3mf.cpp:7472`), so their relative order varies between runs;
/// sort only that block and keep every other member position strict.
pub(super) fn sorted_object_block(mut members: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let mut block: Vec<(String, Vec<u8>)> = members
        .iter()
        .filter(|(name, _)| name.starts_with("3D/Objects/"))
        .cloned()
        .collect();
    block.sort_by(|left, right| left.0.cmp(&right.0));
    let mut block = block.into_iter();
    for member in &mut members {
        if member.0.starts_with("3D/Objects/") {
            *member = block.next().expect("object member count");
        }
    }
    members
}

const SHARED_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/crosshatch-ordering/control.3mf");

/// The two objects of the seed reference one split mesh (a GUI clone shape:
/// `Selection.cpp:3322` shares the mesh pointer, `bbs_3mf.cpp:7365-7400`
/// reuses the owner's resource). Native re-emits that shape with an empty
/// split file for the fully shared object (`:7657-7659`).
#[test]
fn unsliced_saved_shared_mesh_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = native_shared_input(&runner, &root.join("source-shared"));
    check(&runner, &root.join("shared"), &input);
}

#[test]
fn unsliced_saved_shared_seed_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(&runner, &runner.work_dir().join("shared-seed"), SHARED_SEED);
}

const MULTIPART_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/bed-type-selection/empty.3mf");

/// One object with two ordinary parts (a GUI multipart merge shape:
/// `GUI_ObjectList.cpp:3132` copies each selected volume into one object;
/// the writer allocates one resource per volume, `bbs_3mf.cpp:7365-7400`).
#[test]
fn unsliced_saved_multipart_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = native_generated_input(
        &runner,
        &root.join("source-multipart"),
        "tests/parity/bed-type-selection/empty.3mf",
    );
    check(&runner, &root.join("multipart"), &input);
}

#[test]
fn unsliced_saved_multipart_seed_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("multipart-seed"),
        MULTIPART_SEED,
    );
}

/// Write the shared input with live Native at test time; the bytes under test
/// are Native-written, never a committed Native output.
fn native_shared_input(runner: &OrcaRunner, dir: &Path) -> Vec<u8> {
    fs::create_dir_all(dir).unwrap();
    let seed = repo_root().join("tests/parity/crosshatch-ordering/control.3mf");
    let result = std::process::Command::new(runner.bin())
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--arrange", "0", "--export-3mf", "saved.3mf"])
        .arg(&seed)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "Native generation failed in {dir:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::read(dir.join("saved.3mf")).unwrap()
}

/// Round-trip a tracked seed with live Native at test time; the bytes under
/// test are Native-written, never a committed Native output.
pub(super) fn native_generated_input(runner: &OrcaRunner, dir: &Path, seed: &str) -> Vec<u8> {
    fs::create_dir_all(dir).unwrap();
    let result = std::process::Command::new(runner.bin())
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--arrange", "0", "--export-3mf", "saved.3mf"])
        .arg(repo_root().join(seed))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "Native generation failed in {dir:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::read(dir.join("saved.3mf")).unwrap()
}

const MULTIPLATE_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/shared-mesh-centering/plate-local.3mf");

/// Two plates with one ordinary part each, the second object a shared-mesh
/// reuse of the first across the plate boundary (a GUI multi-plate save
/// shape: `PartPlateList::store_to_3mf_structure` writes every plate,
/// `PartPlate.cpp:8422`, and the writer's shared-mesh map has no plate
/// barrier, `bbs_3mf.cpp:7371-7392`).
#[test]
fn unsliced_saved_multiplate_cross_plate_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = native_generated_input(
        &runner,
        &root.join("source-multiplate"),
        "tests/parity/shared-mesh-centering/plate-local.3mf",
    );
    check(&runner, &root.join("multiplate"), &input);
}

#[test]
fn unsliced_saved_multiplate_seed_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("multiplate-seed"),
        MULTIPLATE_SEED,
    );
}

const MULTI_INSTANCE_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/plater-scale/two-instances.3mf");

/// Two instances of one object (a GUI duplicate shape:
/// `Plater::increase_instances` adds a translation-offset copy,
/// `src/slic3r/GUI/Plater.cpp:19298` at `:19315`; the writer emits one
/// plate record per (object, instance), `bbs_3mf.cpp:8575-8605`).
#[test]
fn unsliced_saved_multi_instance_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = native_generated_input(
        &runner,
        &root.join("source-multi-instance"),
        "tests/parity/plater-scale/two-instances.3mf",
    );
    check(&runner, &root.join("multi-instance"), &input);
}

#[test]
fn unsliced_saved_multi_instance_seed_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("multi-instance-seed"),
        MULTI_INSTANCE_SEED,
    );
}
