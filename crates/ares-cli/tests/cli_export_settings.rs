use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::Value;

#[path = "../../../tests/support/native_environment.rs"]
mod native_environment;
#[path = "support/orca_job_appdir.rs"]
mod orca_job_appdir;

#[test]
fn prefers_nonempty_job_appdir_then_versioned_job_appdir_then_fallback() {
    for (primary, versioned, expected) in [
        (Some("primary"), Some("versioned"), "primary"),
        (Some("primary"), None, "primary"),
        (None, Some("versioned"), "versioned"),
        (Some(""), Some("versioned"), "versioned"),
        (Some(""), Some(""), "fallback"),
        (None, None, "fallback"),
    ] {
        let selected = orca_job_appdir::select_job_appdir(
            primary.map(Into::into),
            versioned.map(Into::into),
            "fallback".into(),
        );
        assert_eq!(selected, Path::new(expected), "{primary:?}, {versioned:?}");
    }
}

#[test]
fn exports_complete_project_settings_to_a_file_without_stdout() {
    compare("settings.json", ProjectMutation::None);
}

#[test]
fn exports_complete_project_settings_as_the_only_stdout_document() {
    compare("-", ProjectMutation::None);
}

#[test]
fn exports_normalized_spiral_vase_settings() {
    compare("-", ProjectMutation::SpiralVase);
}

#[test]
fn exports_normalized_spiral_vase_settings_from_whitespace_bool_wire() {
    compare("-", ProjectMutation::SpiralVaseWhitespace);
}

#[test]
fn exports_spiral_settings_with_absent_filament_retract_completion() {
    compare("-", ProjectMutation::SpiralFilamentRetractAbsent);
}

#[test]
fn exports_settings_with_legacy_extruder_spread_to_selectors() {
    compare("-", ProjectMutation::LegacyExtruder);
}

#[derive(Clone, Copy)]
enum ProjectMutation {
    None,
    SpiralVase,
    SpiralVaseWhitespace,
    SpiralFilamentRetractAbsent,
    LegacyExtruder,
}

fn apply_spiral_vase(settings: &mut serde_json::Map<String, Value>, spiral_mode: &str) {
    settings["spiral_mode"] = spiral_mode.into();
    settings["wall_loops"] = "3".into();
    settings["top_shell_layers"] = "3".into();
    settings["sparse_infill_density"] = "10%".into();
    settings["resolution"] = "0.0001".into();
}

fn compare(destination: &str, mutation: ProjectMutation) {
    let Some(binary) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let artifacts = native_environment::value("ARES_PARITY_ARTIFACT_ROOT").unwrap();
    fs::create_dir_all(&artifacts).unwrap();
    let root = tempfile::Builder::new()
        .prefix("export-settings-")
        .tempdir_in(artifacts)
        .unwrap()
        .keep();
    eprintln!("artifacts: {}", root.display());
    let input =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity/orca_cli_ender3.3mf");
    let input = match mutation {
        ProjectMutation::None => input,
        ProjectMutation::SpiralVase => {
            let path = root.join("spiral.3mf");
            rewrite_project_settings(&input, &path, |settings| apply_spiral_vase(settings, "1"));
            path
        }
        ProjectMutation::SpiralVaseWhitespace => {
            let path = root.join("spiral-whitespace.3mf");
            rewrite_project_settings(&input, &path, |settings| apply_spiral_vase(settings, " 1"));
            path
        }
        ProjectMutation::SpiralFilamentRetractAbsent => {
            let path = root.join("spiral-filament-retract-absent.3mf");
            rewrite_project_settings(&input, &path, |settings| {
                apply_spiral_vase(settings, "1");
                settings.remove("filament_retract_when_changing_layer");
            });
            path
        }
        ProjectMutation::LegacyExtruder => {
            let path = root.join("legacy-extruder.3mf");
            rewrite_project_settings(&input, &path, |settings| {
                settings.insert("extruder".to_owned(), "2".into());
                for key in [
                    "sparse_infill_filament_id",
                    "outer_wall_filament_id",
                    "inner_wall_filament_id",
                    "internal_solid_filament_id",
                    "top_surface_filament_id",
                    "bottom_surface_filament_id",
                ] {
                    settings.insert(key.to_owned(), "0".into());
                }
            });
            path
        }
    };
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    let temp = root.join("tmp");
    fs::create_dir(&temp).unwrap();
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();
    let appdir = orca_job_appdir::job_appdir(native_dir.join("app"));
    let native = Command::new(binary)
        .current_dir(&native_dir)
        .env("TMPDIR", temp)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .arg("--datadir")
        .arg(native_dir.join("data"))
        .args(["--export-settings", destination])
        .arg(&input)
        .output()
        .unwrap();
    record(&native_dir, &native);
    assert!(native.status.success(), "Native did not export settings");
    let expected_bytes = settings_bytes(destination, &native_dir, &native);
    let actual = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&ares_dir)
        .args(["--export-settings", destination])
        .arg(&input)
        .output()
        .unwrap();
    record(&ares_dir, &actual);

    assert_eq!(actual.status.code(), native.status.code(), "exit status");
    assert_eq!(actual.stderr, native.stderr, "stderr");
    if destination != "-" {
        assert_eq!(actual.stdout, native.stdout, "stdout");
    }
    let actual_bytes = settings_bytes(destination, &ares_dir, &actual);
    let expected: serde_json::Map<String, Value> = serde_json::from_slice(&expected_bytes).unwrap();
    let actual: serde_json::Map<String, Value> = serde_json::from_slice(&actual_bytes).unwrap();
    let diff = expected
        .keys()
        .chain(actual.keys())
        .filter(|key| expected.get(*key) != actual.get(*key))
        .collect::<std::collections::BTreeSet<_>>();
    assert!(
        diff.is_empty(),
        "settings differ at {} keys: {:?}",
        diff.len(),
        diff.iter().take(25).collect::<Vec<_>>()
    );
    assert!(actual_bytes == expected_bytes, "settings bytes differ");
    let mut expected_files = vec!["exit", "stderr", "stdout"];
    if destination != "-" {
        expected_files.push(destination);
    }
    #[cfg(target_os = "linux")]
    {
        expected_files.push("result.json");
        assert_eq!(
            result_json(&ares_dir),
            result_json(&native_dir),
            "result report"
        );
    }
    expected_files.sort_unstable();
    let mut actual_files: Vec<_> = fs::read_dir(&ares_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    actual_files.sort_unstable();
    assert_eq!(actual_files, expected_files, "export artifacts");
}

#[cfg(target_os = "linux")]
fn result_json(dir: &Path) -> String {
    let mut report = fs::read_to_string(dir.join("result.json")).unwrap();
    // OrcaSlicer.cpp:6293–6294,8126–8127: only elapsed wall-clock seconds may differ.
    for field in ["\"prepare_time\": ", "\"export_time\": "] {
        let start = report.find(field).unwrap() + field.len();
        let digits = report[start..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        assert!(digits > 0, "missing elapsed seconds for {field}");
        report.replace_range(start..start + digits, "0");
    }
    report
}

fn rewrite_project_settings(
    input: &Path,
    output: &Path,
    mutate: impl Fn(&mut serde_json::Map<String, Value>),
) {
    use std::io::{Read, Write};

    let mut original = zip::ZipArchive::new(fs::File::open(input).unwrap()).unwrap();
    let mut project = zip::ZipWriter::new(fs::File::create(output).unwrap());
    for index in 0..original.len() {
        let mut member = original.by_index(index).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut bytes = Vec::new();
            member.read_to_end(&mut bytes).unwrap();
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            mutate(settings.as_object_mut().unwrap());
            project
                .start_file(member.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            project
                .write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else {
            project.raw_copy_file(member).unwrap();
        }
    }
    project.finish().unwrap();
}

fn settings_bytes(destination: &str, dir: &Path, output: &Output) -> Vec<u8> {
    if destination == "-" {
        output.stdout.clone()
    } else {
        fs::read(dir.join(destination)).unwrap()
    }
}

fn record(dir: &Path, output: &Output) {
    fs::write(dir.join("stdout"), &output.stdout).unwrap();
    fs::write(dir.join("stderr"), &output.stderr).unwrap();
    fs::write(dir.join("exit"), format!("{}\n", output.status)).unwrap();
}
