use std::{fs, process::Command};

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        export_3mf_sliced_rejection::rewrite_project,
    },
    golden,
    runner::stages::{self, Stage},
};

#[path = "timelapse_object_exclusions/authored_m73.rs"]
mod authored_m73;
#[path = "timelapse_object_exclusions/body_export.rs"]
mod body_export;
#[path = "timelapse_object_exclusions/cooling_dwell.rs"]
mod cooling_dwell;
#[path = "timelapse_object_exclusions/estimated_time.rs"]
mod estimated_time;
#[path = "timelapse_object_exclusions/filament_mask_endings.rs"]
mod filament_mask_endings;
#[path = "timelapse_object_exclusions/total_layer.rs"]
mod total_layer;

const SNAPSHOT: &[u8] =
    include_bytes!("../../../../tests/parity/timelapse-object-exclusions/h2c-snapshot.3mf");
const NO_SNAPSHOT: &[u8] =
    include_bytes!("../../../../tests/parity/timelapse-object-exclusions/h2c-no-snapshot.3mf");

#[test]
fn traditional_timelapse_avoids_the_rightmost_objects_camera_exclusion() {
    compare(SNAPSHOT, "h2c-snapshot-", true);
}

#[test]
fn the_same_project_with_an_empty_timelapse_template_emits_no_snapshot() {
    compare(NO_SNAPSHOT, "h2c-no-snapshot-", false);
}

#[test]
fn smooth_timelapse_respects_photo_head_height_clearance() {
    compare(&smooth(SNAPSHOT), "h2c-smooth-clearance-", true);
}

#[test]
fn smooth_tower_prints_without_snapshots_when_the_template_is_empty() {
    compare(&smooth(NO_SNAPSHOT), "h2c-smooth-no-snapshot-", false);
}

fn smooth(project: &[u8]) -> Vec<u8> {
    rewrite_project(project, |name, content| {
        if name != "Metadata/project_settings.config" {
            return content.to_owned();
        }
        let mut settings: serde_json::Value = serde_json::from_str(content).unwrap();
        settings["timelapse_type"] = serde_json::json!("1");
        serde_json::to_string(&settings).unwrap()
    })
}

fn compare(project: &[u8], label: &str, snapshot: bool) {
    compare_with_native_check(project, label, snapshot, |_| {});
}

fn compare_with_native_check(
    project: &[u8],
    label: &str,
    snapshot: bool,
    check: impl FnOnce(&str),
) {
    compare_project(project, label, |native| {
        assert!(native.contains("\n; WIPE_TOWER_START\n"));
        let mut commands = native
            .lines()
            .map(str::trim_start)
            .filter(|line| line.starts_with("M9711 "));
        if snapshot {
            assert!(
                commands.any(|line| line.contains(" U") && line.contains(" V")),
                "missing a positional snapshot"
            );
        } else {
            assert_eq!(commands.next(), None);
        }
        check(native);
    });
}

fn compare_project(project: &[u8], label: &str, check: impl FnOnce(&str)) {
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
    check(&native);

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
