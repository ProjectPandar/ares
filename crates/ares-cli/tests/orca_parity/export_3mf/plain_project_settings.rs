use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

const PROJECT_SETTINGS: &str = "Metadata/project_settings.config";

macro_rules! plain_project_settings_case {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            compare_plain_project_settings($file);
        }
    };
}

plain_project_settings_case!(
    unsliced_plain_bambu_boundary_empty_project_settings_matches_native,
    "bambu-boundary-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_bambu_boundary_nonempty_project_settings_matches_native,
    "bambu-boundary-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_bambu_modern_empty_project_settings_matches_native,
    "bambu-modern-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_bambu_modern_nonempty_project_settings_matches_native,
    "bambu-modern-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_bambu_modern_unknown_project_settings_matches_native,
    "bambu-modern-unknown-project-config.3mf"
);
plain_project_settings_case!(
    unsliced_plain_old_untagged_orca_empty_project_settings_matches_native,
    "old-untagged-orca-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_old_untagged_orca_nonempty_project_settings_matches_native,
    "old-untagged-orca-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_other_empty_project_settings_matches_native,
    "other-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_other_nonempty_project_settings_matches_native,
    "other-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_other_unknown_project_settings_matches_native,
    "other-unknown-project-config.3mf"
);
plain_project_settings_case!(
    unsliced_plain_prusa_empty_project_settings_matches_native,
    "prusa-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_prusa_nonempty_project_settings_matches_native,
    "prusa-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_empty_project_settings_matches_native,
    "tagged-orca-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_nonempty_project_settings_matches_native,
    "tagged-orca-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_precedence_empty_project_settings_matches_native,
    "tagged-orca-precedence-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_precedence_nonempty_project_settings_matches_native,
    "tagged-orca-precedence-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_unknown_project_settings_matches_native,
    "tagged-orca-unknown-project-config.3mf"
);

fn compare_plain_project_settings(file: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    fs::copy(
        repo_root()
            .join("tests/parity/three-mf-geometry-import")
            .join(file),
        dir.join(file),
    )
    .unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--export-3mf", "export.3mf"])
                .arg(file),
        )
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &archive_members(&path), &path);
}

#[test]
fn unsliced_direct_stl_completes_process_and_flush_vectors() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let native = compare_direct_stl(
        &runner,
        &runner.work_dir().join("direct-stl-all"),
        &[&presets.machine, &presets.process],
        Some(&presets.filament),
    );
    assert_eq!(vector_len(&native, "travel_speed"), 8);
    assert_eq!(native["flush_multiplier"], json!(["0.3", "1", "1", "1"]));
}

#[test]
fn unsliced_direct_stl_completes_flush_multiplier_without_process() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let native = compare_direct_stl(
        &runner,
        &runner.work_dir().join("direct-stl-flush"),
        &[&presets.machine],
        Some(&presets.filament),
    );
    assert_eq!(vector_len(&native, "travel_speed"), 1);
    assert_eq!(native["flush_multiplier"], json!(["0.3", "1", "1", "1"]));
}

#[test]
fn unsliced_direct_stl_completes_process_vectors_without_machine() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let native = compare_direct_stl(
        &runner,
        &runner.work_dir().join("direct-stl-process"),
        &[&presets.process],
        Some(&presets.filament),
    );
    assert_eq!(vector_len(&native, "travel_speed"), 8);
    assert_eq!(vector_len(&native, "flush_multiplier"), 1);
}

#[test]
fn unsliced_direct_stl_completes_process_vectors_without_filament() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let native = compare_direct_stl(
        &runner,
        &runner.work_dir().join("direct-stl-no-filament"),
        &[&presets.machine, &presets.process],
        None,
    );
    assert_eq!(vector_len(&native, "travel_speed"), 8);
    assert_eq!(vector_len(&native, "flush_multiplier"), 1);
}

#[test]
fn unsliced_direct_stl_preserves_vectors_for_filament_only() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let native = compare_direct_stl(
        &runner,
        &runner.work_dir().join("direct-stl-filament"),
        &[],
        Some(&presets.filament),
    );
    assert_eq!(vector_len(&native, "travel_speed"), 1);
    assert_eq!(vector_len(&native, "flush_multiplier"), 1);
}

#[test]
fn unsliced_saved_project_completes_process_vectors_in_overlay() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let native = compare_saved_project(
        &runner,
        &runner.work_dir().join("saved-all"),
        &[&presets.machine, &presets.process],
        Some(&presets.filament),
    );
    assert_eq!(vector_len(&native, "travel_speed"), 8);
    assert_eq!(vector_len(&native, "flush_multiplier"), 4);
}

#[test]
fn unsliced_saved_project_preserves_vectors_without_process() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = snapmaker_presets();
    let native = compare_saved_project(
        &runner,
        &runner.work_dir().join("saved-flush"),
        &[&presets.machine],
        Some(&presets.filament),
    );
    assert_eq!(vector_len(&native, "travel_speed"), 8);
    assert_eq!(vector_len(&native, "flush_multiplier"), 4);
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

fn compare_direct_stl(
    runner: &OrcaRunner,
    root: &Path,
    settings: &[&PathBuf],
    filament: Option<&PathBuf>,
) -> Value {
    let model = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    let args = profile_args(settings, filament, "tiny-cube.stl", "export.3mf");
    compare_project_settings(runner, root, &model, "tiny-cube.stl", &args)
}

fn compare_saved_project(
    runner: &OrcaRunner,
    root: &Path,
    settings: &[&PathBuf],
    filament: Option<&PathBuf>,
) -> Value {
    let seed = root.join("seed");
    fs::create_dir_all(&seed).unwrap();
    let model = repo_root().join("tests/parity/inspect-paint-tiny/tiny-cube.stl");
    fs::copy(&model, seed.join("tiny-cube.stl")).unwrap();
    let presets = snapmaker_presets();
    let seed_args = profile_args(
        &[&presets.machine, &presets.process],
        Some(&presets.filament),
        "tiny-cube.stl",
        "saved.3mf",
    );
    let output = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&seed)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(&seed_args),
    );
    assert!(
        output.status.success(),
        "Native seed failed in {}: {}",
        seed.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = seed.join("saved.3mf");
    let args = profile_args(settings, filament, "saved.3mf", "export.3mf");
    compare_project_settings(runner, root, &saved, "saved.3mf", &args)
}

fn profile_args(
    settings: &[&PathBuf],
    filament: Option<&PathBuf>,
    input: &str,
    output: &str,
) -> Vec<String> {
    let mut args = Vec::new();
    if !settings.is_empty() {
        let joined = settings
            .iter()
            .map(|path| path.to_str().unwrap())
            .collect::<Vec<_>>()
            .join(";");
        args.extend(["--load-settings".to_owned(), joined]);
    }
    if let Some(filament) = filament {
        args.extend([
            "--load-filaments".to_owned(),
            filament.to_str().unwrap().to_owned(),
        ]);
    }
    args.extend([
        "--export-3mf".to_owned(),
        output.to_owned(),
        input.to_owned(),
    ]);
    args
}

fn compare_project_settings(
    runner: &OrcaRunner,
    root: &Path,
    source: &Path,
    input: &str,
    args: &[String],
) -> Value {
    let run = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(source, cwd.join(input)).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(args),
        );
        assert!(
            output.status.success(),
            "{bin:?} failed in {}: {}",
            cwd.display(),
            String::from_utf8_lossy(&output.stderr)
        );
        let members = archive_members(&cwd.join("export.3mf"));
        let bytes = members
            .into_iter()
            .find(|(name, _)| name == PROJECT_SETTINGS)
            .unwrap_or_else(|| panic!("missing {PROJECT_SETTINGS} in {cwd:?}"))
            .1;
        fs::write(cwd.join("project_settings.config"), &bytes).unwrap();
        let value = serde_json::from_slice(&bytes).unwrap();
        (bytes, value)
    };
    let (native_bytes, native_value) = run(runner.bin(), "native");
    let (ares_bytes, _) = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert!(
        native_bytes == ares_bytes,
        "project settings differ in {}",
        root.display()
    );
    native_value
}

fn vector_len(settings: &Value, key: &str) -> usize {
    settings[key].as_array().unwrap().len()
}
