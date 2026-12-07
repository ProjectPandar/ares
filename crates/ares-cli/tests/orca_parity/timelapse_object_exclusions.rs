use std::{fs, process::Command};

use crate::{
    OrcaRunner, artifacts,
    case_support::cli_compatible_expression_group::stage_installed_cli,
    golden,
    runner::stages::{self, Stage},
};

#[test]
fn traditional_timelapse_avoids_the_rightmost_objects_camera_exclusion() {
    compare(
        include_bytes!("../../../../tests/parity/timelapse-object-exclusions/h2c-snapshot.3mf"),
        "h2c-snapshot-",
        true,
    );
}

#[test]
fn the_same_project_with_an_empty_timelapse_template_emits_no_snapshot() {
    compare(
        include_bytes!("../../../../tests/parity/timelapse-object-exclusions/h2c-no-snapshot.3mf"),
        "h2c-no-snapshot-",
        false,
    );
}

fn compare(project: &[u8], label: &str, snapshot: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(root.join("input.3mf"), project).unwrap();
    fs::create_dir(root.join("native")).unwrap();
    stages::run_live(
        runner.bin(),
        ["--slice", "1", "--outputdir", "native", "input.3mf"].map(str::to_owned),
        Stage::Slice,
        &root,
    )
    .unwrap_or_else(|err| panic!("{err}; {root:?}"));
    let native = fs::read_to_string(root.join("native/plate_1.gcode")).unwrap();
    assert!(native.contains("\n; WIPE_TOWER_START\n"), "{root:?}");
    let mut commands = native
        .lines()
        .map(str::trim_start)
        .filter(|line| line.starts_with("M9711 "));
    if snapshot {
        assert!(
            commands.any(|line| line.contains(" U") && line.contains(" V")),
            "missing a positional snapshot: {root:?}"
        );
    } else {
        assert_eq!(commands.next(), None, "{root:?}");
    }

    let ares = stage_installed_cli(&root);
    fs::create_dir(root.join("ares")).unwrap();
    let output = Command::new(ares)
        .args(["--slice", "1", "--outputdir", "ares", "input.3mf"])
        .current_dir(&root)
        .output()
        .unwrap();
    fs::write(root.join("ares.stdout"), output.stdout).unwrap();
    fs::write(root.join("ares.stderr"), output.stderr).unwrap();
    assert!(output.status.success(), "{root:?}: {}", output.status);
    let actual = fs::read(root.join("ares/plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(native.as_bytes(), &actual)
        .unwrap_or_else(|err| panic!("{err}; {root:?}"));
}
