use std::fs;
use std::path::{Path, PathBuf};

use super::{archive_members, compare_archive_members};
use crate::{
    OrcaRunner,
    runner::{repo_root, stages},
};

#[path = "plate_membership/empty_plate_recenter.rs"]
mod empty_plate_recenter;

const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const PROJECT_SETTINGS: &str = "Metadata/project_settings.config";

#[test]
fn saved_instance_below_the_bed_minimum_stays_unassigned() {
    check_offset_bed(false);
}

#[test]
fn repaired_instance_below_the_bed_minimum_stays_unassigned() {
    check_offset_bed(true);
}

fn check_offset_bed(repair: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/Snapmaker");
    let machine = profiles.join("machine/Snapmaker U1 (0.4 nozzle).json");
    let process = profiles.join("process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json");
    let filament = profiles.join("filament/Generic PETG @U1 0.4 nozzle.json");
    let cube = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    // Native cannot arrange this tiny hull, so it stays at (0, 0) outside the U1 bed.
    stages::run_live(
        runner.bin(),
        [
            "--load-settings".to_owned(),
            format!("{};{}", machine.display(), process.display()),
            "--load-filaments".to_owned(),
            filament.to_str().unwrap().to_owned(),
            "--arrange".to_owned(),
            "1".to_owned(),
            "--nozzle-volume-type".to_owned(),
            "Standard,Standard,Standard,Standard".to_owned(),
            "--export-3mf".to_owned(),
            "saved.3mf".to_owned(),
            cube.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        root,
    )
    .unwrap();
    let saved = fs::read(root.join("saved.3mf")).unwrap();
    assert_export_matches_native(&runner, root, &saved, repair);
}

#[test]
fn unsliced_export_reassigns_absent_selected_plate_instance_geometrically() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("selected-plate-absent");
    let input = repo_root().join("tests/parity/object-layer-profiles/selected-plate-absent.3mf");
    assert_export_matches_native(&runner, &root, &fs::read(input).unwrap(), false);
}

#[test]
fn unsliced_direct_stl_omits_off_bed_instance_with_automatic_placement() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let model = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    assert_direct_stl_export_matches_native(
        &runner,
        &runner.work_dir().join("direct-stl-auto-off-bed"),
        DirectStlCase {
            model: &model,
            settings: &[&presets.machine, &presets.process],
            filament: Some(&presets.filament),
            flags: &[],
            instance_on_plate: false,
        },
    );
}

#[test]
fn unsliced_direct_stl_omits_off_bed_instance_when_arranged() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let model = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    assert_direct_stl_export_matches_native(
        &runner,
        &runner.work_dir().join("direct-stl-arranged-off-bed"),
        DirectStlCase {
            model: &model,
            settings: &[&presets.machine, &presets.process],
            filament: Some(&presets.filament),
            flags: &["--arrange", "1"],
            instance_on_plate: false,
        },
    );
}

#[test]
fn unsliced_direct_stl_omits_off_bed_instance_with_machine_only() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let model = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    assert_direct_stl_export_matches_native(
        &runner,
        &runner.work_dir().join("direct-stl-machine-only-off-bed"),
        DirectStlCase {
            model: &model,
            settings: &[&presets.machine],
            filament: Some(&presets.filament),
            flags: &[],
            instance_on_plate: false,
        },
    );
}

#[test]
fn unsliced_direct_stl_omits_off_bed_instance_without_filament() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let model = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    assert_direct_stl_export_matches_native(
        &runner,
        &runner.work_dir().join("direct-stl-no-filament-off-bed"),
        DirectStlCase {
            model: &model,
            settings: &[&presets.machine, &presets.process],
            filament: None,
            flags: &[],
            instance_on_plate: false,
        },
    );
}

#[test]
fn unsliced_direct_stl_keeps_arranged_cube_on_plate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let model = repo_root().join("tests/parity/cube10.stl");
    assert_direct_stl_export_matches_native(
        &runner,
        &runner.work_dir().join("direct-stl-repaired-arranged-cube"),
        DirectStlCase {
            model: &model,
            settings: &[&presets.machine, &presets.process],
            filament: Some(&presets.filament),
            flags: &["--arrange", "1", "--repair"],
            instance_on_plate: true,
        },
    );
}

#[test]
fn unsliced_direct_stl_keeps_origin_instance_on_default_plate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let model = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    assert_direct_stl_export_matches_native(
        &runner,
        &runner.work_dir().join("direct-stl-default-plate"),
        DirectStlCase {
            model: &model,
            settings: &[&presets.process],
            filament: Some(&presets.filament),
            flags: &[],
            instance_on_plate: true,
        },
    );
}

#[test]
fn unsliced_direct_stl_keeps_origin_instance_with_filament_only() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let model = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    assert_direct_stl_export_matches_native(
        &runner,
        &runner.work_dir().join("direct-stl-filament-only"),
        DirectStlCase {
            model: &model,
            settings: &[],
            filament: Some(&presets.filament),
            flags: &[],
            instance_on_plate: true,
        },
    );
}

struct SnapmakerPresets {
    machine: PathBuf,
    process: PathBuf,
    filament: PathBuf,
}

fn snapmaker_presets() -> SnapmakerPresets {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/Snapmaker");
    SnapmakerPresets {
        machine: profiles.join("machine/Snapmaker U1 (0.4 nozzle).json"),
        process: profiles.join("process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json"),
        filament: profiles.join("filament/Generic PETG @U1 0.4 nozzle.json"),
    }
}

struct DirectStlCase<'a> {
    model: &'a Path,
    settings: &'a [&'a PathBuf],
    filament: Option<&'a PathBuf>,
    flags: &'a [&'a str],
    instance_on_plate: bool,
}

fn assert_direct_stl_export_matches_native(
    runner: &OrcaRunner,
    root: &Path,
    case: DirectStlCase<'_>,
) {
    let filename = case.model.file_name().unwrap().to_str().unwrap();
    let mut args = Vec::new();
    if !case.settings.is_empty() {
        let settings = case
            .settings
            .iter()
            .map(|path| path.to_str().unwrap())
            .collect::<Vec<_>>()
            .join(";");
        args.extend(["--load-settings".to_owned(), settings]);
    }
    if let Some(filament) = case.filament {
        args.extend([
            "--load-filaments".to_owned(),
            filament.to_str().unwrap().to_owned(),
        ]);
    }
    args.extend(case.flags.iter().map(|&flag| flag.to_owned()));
    args.extend([
        "--export-3mf".to_owned(),
        "export.3mf".to_owned(),
        filename.to_owned(),
    ]);
    // The same direct route has a separate plate-config vector residual; keep
    // this check focused on model membership and the other archive members.
    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(case.model, cwd.join(filename)).unwrap();
        let result = crate::runner::native_command::output(
            std::process::Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(&args),
        );
        assert!(
            result.status.success(),
            "{bin:?} failed in {cwd:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&cwd.join("export.3mf"))
    };
    let mut native = export(runner.bin(), "native");
    let mut ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let instance_on_plate = |members: &[(String, Vec<u8>)]| {
        let (_, bytes) = members
            .iter()
            .find(|(name, _)| name == MODEL_SETTINGS)
            .unwrap_or_else(|| panic!("missing {MODEL_SETTINGS} in {root:?}"));
        String::from_utf8_lossy(bytes).contains("<model_instance>")
    };
    assert_eq!(
        instance_on_plate(&native),
        case.instance_on_plate,
        "Native plate membership in {root:?}"
    );
    assert_eq!(
        instance_on_plate(&ares),
        case.instance_on_plate,
        "Ares plate membership in {root:?}"
    );
    native.sort_by(|left, right| left.0.cmp(&right.0));
    ares.sort_by(|left, right| left.0.cmp(&right.0));
    native.retain(|(name, _)| name != PROJECT_SETTINGS);
    ares.retain(|(name, _)| name != PROJECT_SETTINGS);
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

fn assert_export_matches_native(runner: &OrcaRunner, root: &Path, source: &[u8], repair: bool) {
    let native = export(root, "native", runner.bin(), source, repair);
    let ares = export(
        root,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        source,
        repair,
    );
    // Split-member order is not stable upstream (the exporter's
    // object map iterates in allocation order), so compare payloads
    // by member name; membership itself is in the plate records.
    let mut native = native;
    let mut ares = ares;
    native.sort_by(|left, right| left.0.cmp(&right.0));
    ares.sort_by(|left, right| left.0.cmp(&right.0));
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

fn export(
    root: &Path,
    label: &str,
    bin: &Path,
    input: &[u8],
    repair: bool,
) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let result = crate::runner::native_command::output(
        std::process::Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(repair.then_some("--repair"))
            .args(["--arrange", "0", "--export-3mf", "export.3mf", "input.3mf"]),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive_members(&cwd.join("export.3mf"))
}
