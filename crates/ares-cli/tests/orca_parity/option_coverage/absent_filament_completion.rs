//! Absent variant-key completion at the project-settings writers
//! (`PrintConfig.cpp:8931-8941,10153-10161`, `Preset.cpp:331-368`): an
//! absent non-override variant key takes its definition default per
//! variant. Override keys and non-variant filament keys keep their
//! previous absent handling here; their values come from the composed
//! preset layer, not from layout alone. Explicit values and the
//! single-filament layout are unchanged.
use crate::OrcaRunner;
use serde_json::Value;
use std::{fs, path::Path, process::Command};
use zip::read::ZipArchive;

const COHORT: [&str; 11] = [
    "filament_retract_length_nc",
    "filament_ramming_volumetric_speed_nc",
    "filament_ramming_travel_time_nc",
    "filament_pre_cooling_temperature_nc",
    "filament_change_length_nc",
    "filament_prime_volume_nc",
    "filament_retract_length_toolchange",
    "filament_retract_restart_extra_toolchange",
    "filament_retract_after_wipe",
    "filament_retract_before_wipe",
    "filament_retraction_length",
];

fn fixture(rel: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn project_settings(archive: &[u8]) -> Value {
    let mut zip = ZipArchive::new(std::io::Cursor::new(archive)).unwrap();
    let mut member = zip.by_name("Metadata/project_settings.config").unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string(&mut member, &mut text).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn cohort(settings: &Value) -> Vec<Value> {
    COHORT
        .iter()
        .map(|key| settings.get(*key).cloned().unwrap_or(Value::Null))
        .collect()
}

fn invoke(bin: &Path, cwd: &Path, args: &[String]) {
    let output = Command::new(bin)
        .current_dir(cwd)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{} failed: {}",
        bin.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn run_export(bin: &Path, args: &[String], work: &Path, tag: &str) -> Vec<u8> {
    let dir = work.join(tag);
    fs::create_dir_all(&dir).unwrap();
    let out = dir.join("export.3mf");
    let argv: Vec<String> = args
        .iter()
        .map(|arg| {
            if arg == "@OUT@" {
                out.to_str().unwrap().to_owned()
            } else {
                arg.clone()
            }
        })
        .collect();
    invoke(bin, &dir, &argv);
    fs::read(&out).unwrap()
}

fn repeated(token: &str, count: usize) -> Vec<Value> {
    vec![Value::String(token.to_owned()); count]
}

#[test]
fn unsliced_single_filament_absent_key_keeps_default() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("absent filament completion requires Native OrcaSlicer");
        return;
    };
    let input = fixture("tests/parity/belt-placement/across.3mf");
    let argv = vec![
        "--export-3mf".to_owned(),
        "@OUT@".to_owned(),
        input.to_str().unwrap().to_owned(),
    ];
    let native = run_export(runner.bin(), &argv, runner.work_dir(), "n1");
    let ares = run_export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        runner.work_dir(),
        "a1",
    );
    let native_settings = project_settings(&native);
    assert_eq!(
        cohort(&project_settings(&ares)),
        cohort(&native_settings),
        "single-filament cohort is unchanged"
    );
    assert_eq!(
        native_settings["filament_retract_length_nc"],
        Value::Array(repeated("10", 1)),
        "Native premise: single filament keeps the definition default"
    );
}

fn gcode_cohort(bin: &Path, input: &Path, work: &Path, tag: &str) -> Vec<Option<String>> {
    let dir = work.join(tag);
    let out = dir.join("out");
    fs::create_dir_all(&out).unwrap();
    invoke(
        bin,
        &dir,
        &[
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            out.to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ],
    );
    let text = fs::read_to_string(out.join("plate_1.gcode")).unwrap();
    COHORT
        .iter()
        .map(|key| {
            let prefix = format!("; {key} = ");
            let mut lines = text
                .lines()
                .filter(|line| line.starts_with(&prefix))
                .map(str::to_owned);
            let first = lines.next();
            assert!(lines.next().is_none(), "at most one config line for {key}");
            first
        })
        .collect()
}

#[test]
fn sliced_gcode_absent_multi_filament_footer_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("absent filament completion requires Native OrcaSlicer");
        return;
    };
    let input = fixture("tests/parity/belt-placement/ir3-v2-single-part-four-slots-slot4.3mf");
    let native = gcode_cohort(runner.bin(), &input, runner.work_dir(), "gn");
    let ares = gcode_cohort(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &input,
        runner.work_dir(),
        "ga",
    );
    assert_eq!(ares, native, "sliced G-code absent completion cohort");
    let retract = COHORT
        .iter()
        .position(|key| *key == "filament_retract_length_nc")
        .unwrap();
    assert_eq!(
        native[retract], None,
        "Native premise: all-nil override line is omitted"
    );
    let change = COHORT
        .iter()
        .position(|key| *key == "filament_change_length_nc")
        .unwrap();
    assert_eq!(
        native[change].as_deref(),
        Some("; filament_change_length_nc = 10,10,10,10")
    );
    let prime = COHORT
        .iter()
        .position(|key| *key == "filament_prime_volume_nc")
        .unwrap();
    assert_eq!(
        native[prime].as_deref(),
        Some("; filament_prime_volume_nc = 60,60,60,60")
    );
}

#[test]
fn sliced_project_settings_absent_variant_default_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("absent filament completion requires Native OrcaSlicer");
        return;
    };
    let input = fixture("tests/parity/remaining-filament-variants/all-nil.3mf");
    let argv = vec![
        "--slice".to_owned(),
        "0".to_owned(),
        "--export-3mf".to_owned(),
        "@OUT@".to_owned(),
        input.to_str().unwrap().to_owned(),
    ];
    let native = run_export(runner.bin(), &argv, runner.work_dir(), "sn");
    let ares = run_export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        runner.work_dir(),
        "sa",
    );
    let native_settings = project_settings(&native);
    assert_eq!(
        cohort(&project_settings(&ares)),
        cohort(&native_settings),
        "sliced project settings cohort for explicit-nil input"
    );
    assert_eq!(
        native_settings["filament_pre_cooling_temperature_nc"],
        Value::Array(repeated("0", 4)),
        "Native premise: absent variant key is default per variant"
    );
    assert_eq!(
        native_settings["filament_retract_length_nc"],
        Value::Array(vec![Value::String("nil".to_owned()); 3]),
        "explicit nil values are preserved"
    );
}
