use super::{
    ConfigOverrides, GenerationMetadata, NativeCase, OrcaRunner, SlicerContext, fs, repo_root,
};
use crate::runner::{application, stages};

#[test]
fn h2c_manual_hybrid_slice0_legacy_ares_uses_existing_limit_column() {
    // Native reads past the missing Hybrid machine-limit column (GCode.cpp:5457).
    let root = case_root("legacy-ares-only");
    let project = load("filament-group-flush-mechanisms/h2c_manual_multi_nozzle_hybrid.3mf");
    fs::write(root.join("input.3mf"), &project).unwrap();
    let (api, cli) = run_ares(&root, &project);
    let api = api.unwrap_or_else(|error| panic!("{root:?}: {error}"));
    assert!(cli.status.success(), "{root:?}");
    assert!(
        api == fs::read(root.join("ares.cli.gcode")).unwrap(),
        "{root:?}"
    );
    let output = String::from_utf8(api).unwrap();
    assert!(output.contains("\n; filament_map = 1,2,1\n"));
    assert!(output.contains("\n; filament_nozzle_map = 0,1,0\n"));
    assert!(output.contains("\n; filament_volume_map = 0,2,0\n"));
    assert!(output.contains("\n; machine_max_speed_e = 30,30\n"));
    assert!(output.contains("\nM203 X1000 Y1000 Z20 E30\n"));
}

#[test]
fn h2c_manual_hybrid_slice0_legacy_standard_control_matches_native() {
    compare_slice0(
        "legacy-standard",
        "filament-group-flush-mechanisms/h2c_manual_multi_nozzle.3mf",
        &[
            ("nozzle_volume_type", "Standard,Standard"),
            ("filament_map", "1,2,1"),
            ("filament_nozzle_map", "0,1,0"),
            ("filament_volume_map", "0,0,0"),
        ],
    );
}

#[test]
fn h2c_manual_hybrid_slice0_mixed_standard_matches_native() {
    compare_slice0(
        "mixed-standard",
        "h2c-manual-hybrid/mixed-standard.3mf",
        &[
            ("filament_map", "2"),
            ("filament_nozzle_map", "1"),
            ("filament_volume_map", "0"),
            ("filament_map_2", "1"),
            ("filament_max_volumetric_speed", "25"),
        ],
    );
}

#[test]
fn h2c_manual_hybrid_slice0_mixed_high_flow_matches_native() {
    compare_slice0(
        "mixed-high-flow",
        "h2c-manual-hybrid/mixed-high-flow.3mf",
        &[
            ("filament_map", "2"),
            ("filament_nozzle_map", "4"),
            ("filament_volume_map", "1"),
            ("filament_map_2", "2"),
            ("filament_max_volumetric_speed", "40"),
        ],
    );
}

fn compare_slice0(label: &str, fixture: &str, expected: &[(&str, &str)]) {
    let project = load(fixture);
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice_live(
        &runner,
        &project,
        &format!("h2c-manual-hybrid-slice0-{label}-"),
    );
    assert!(case.native.contains("\n; filament_map_mode = Manual\n"));
    for (key, value) in expected {
        assert!(
            case.native.contains(&format!("\n; {key} = {value}\n")),
            "{key}: {:?}",
            case.root
        );
    }
    case.compare(GenerationMetadata::default());
}

#[test]
fn h2c_manual_hybrid_slice0_unavailable_head_matches_native_rejection() {
    const ERROR: &str = "Group error in manual mode. Please check nozzle count or regroup.";
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let project = load("h2c-manual-hybrid/unavailable-left.3mf");
    let root = case_root("unavailable-head");
    let input = root.join("input.3mf");
    let native = root.join("native");
    fs::write(&input, &project).unwrap();
    fs::create_dir(&native).unwrap();
    let failure = stages::run_live(
        runner.bin(),
        [
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            native.to_str().unwrap().into(),
            input.to_str().unwrap().into(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap_err();
    let captured = failure.captured.unwrap();
    assert_eq!(captured.code, Some(if cfg!(unix) { 156 } else { -100 }));
    assert_eq!(captured.stdout, b"run found error, return -100, exit...\n");
    assert_eq!(captured.stderr, format!("{ERROR}\n").as_bytes());
    assert!(!native.join("plate_1.gcode").exists());

    let (api, cli) = run_ares(&root, &project);
    assert!(!root.join("ares.cli.gcode").exists());
    assert_eq!(cli.status.code(), captured.code);
    assert_eq!(cli.stdout, captured.stdout);
    assert_eq!(cli.stderr, captured.stderr);
    assert!(matches!(api, Err(ares_core::SliceError::Slicing { message, .. }) if message == ERROR));
}

fn run_ares(
    root: &std::path::Path,
    project: &[u8],
) -> (Result<Vec<u8>, ares_core::SliceError>, std::process::Output) {
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            project,
            GenerationMetadata::default(),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    let cli_path = root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(
        root.join("ares.api.error"),
        format!("{:?}\n", api.as_ref().err()),
    )
    .unwrap();
    fs::write(
        root.join("ares.cli.exit"),
        format!("{:?}\n", cli.status.code()),
    )
    .unwrap();
    fs::write(root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    (api, cli)
}

fn case_root(label: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("h2c-manual-hybrid-slice0-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn load(fixture: &str) -> Vec<u8> {
    fs::read(repo_root().join("tests/parity").join(fixture)).unwrap()
}
