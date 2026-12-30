use crate::runner::native_command::Command;
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::super::super::native_api_cli::NativeCase;
use crate::OrcaRunner;

#[path = "filament_group_h2c_auto_flush/detailed_inventory.rs"]
mod detailed_inventory;
#[path = "filament_group_h2c_auto_flush/dynamic_map.rs"]
mod dynamic_map;
#[path = "filament_group_h2c_auto_flush/hybrid.rs"]
mod hybrid;
#[path = "filament_group_h2c_auto_flush/hybrid_failure.rs"]
mod hybrid_failure;
#[path = "filament_group_h2c_auto_flush/inventory_failure.rs"]
mod inventory_failure;
#[path = "filament_group_h2c_auto_flush/layered_placeholders.rs"]
mod layered_placeholders;
#[path = "filament_group_h2c_auto_flush/match_mode.rs"]
mod match_mode;
#[path = "filament_group_h2c_auto_flush/mixed_slot.rs"]
mod mixed_slot;

// Saved stock H2C 0.4 settings with one synthetic 10 mm cube and one PLA slot.
const PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_one_filament.3mf"
));
const ARGV: [&str; 5] = ["--slice", "1", "--outputdir", "out", "input.3mf"];
const TWO_FILAMENT_PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_h2c_two_defined_xy.3mf"
));
const FOUR_FILAMENT_PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_h2c_four_flush_split_defined_xy.3mf"
));
const FOUR_PLA_PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_four_pla.3mf"
));

const THIRTEEN_FILAMENT_PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_h2c_thirteen_defined_xy.3mf"
));

#[test]
fn h2c_auto_flush_groups_two_used_filaments_with_defined_change_position() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = prepare(
        runner.work_dir(),
        "two-used-filaments",
        TWO_FILAMENT_PROJECT,
        json!({}),
    );
    let native = slice(runner.bin(), &case, "native");
    let actual = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &case, "ares");
    assert!(native.contains("G1 X250 Y265 F12000"));
    assert_eq!(maps(&actual), maps(&native));
}

#[test]
fn h2c_auto_flush_uses_flush_cost_for_a_nontrivial_multicolor_split() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = prepare(
        runner.work_dir(),
        "four-flush-split",
        FOUR_FILAMENT_PROJECT,
        json!({}),
    );
    let native = slice(runner.bin(), &case, "native");
    let actual = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &case, "ares");
    assert!(native.contains("G1 X250 Y265 F12000"));
    assert_ne!(maps(&native)[0], "1,1,1,1");
    assert_eq!(maps(&actual), maps(&native));
}

#[test]
fn h2c_auto_flush_thirteen_used_filaments_match_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = prepare(
        runner.work_dir(),
        "thirteen-used-filaments",
        THIRTEEN_FILAMENT_PROJECT,
        json!({}),
    );
    let native = slice(runner.bin(), &case, "native");
    let actual = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &case, "ares");
    assert!(native.contains("G1 X250 Y265 F12000"));
    assert_eq!(maps(&actual), maps(&native));
}

#[test]
fn h2c_manual_thirteen_used_filaments_match_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = prepare(
        runner.work_dir(),
        "thirteen-manual-used-filaments",
        THIRTEEN_FILAMENT_PROJECT,
        json!({
            "filament_map_mode": "Manual",
            "filament_map": [
                "1", "2", "1", "2", "1", "2", "1", "2", "1", "2", "1", "2", "1"
            ],
        }),
    );
    let native = slice(runner.bin(), &case, "native");
    let actual = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &case, "ares");
    assert!(native.contains("\n; filament_map_mode = Manual\n"));
    assert_eq!(maps(&actual), maps(&native));
}

#[test]
fn h2c_auto_flush_uses_the_same_physical_nozzle_as_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let root = runner.work_dir();
    for (name, update, expected) in [
        ("stock-counts", json!({}), ["2", "0", "1"]),
        (
            "master-one",
            json!({"master_extruder_id": "1"}),
            ["1", "0", "0"],
        ),
        (
            "one-nozzle-per-extruder",
            json!({"extruder_max_nozzle_count": ["1", "1"]}),
            ["2", "0", "1"],
        ),
    ] {
        let case = prepare(root, name, PROJECT, update);
        let native = slice(runner.bin(), &case, "native");
        let actual = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &case, "ares");
        assert_eq!(maps(&native), expected, "{name}: Native assignment");
        assert_eq!(maps(&actual), maps(&native), "{name}: Ares assignment");
    }
}

#[test]
fn h2c_auto_flush_two_pla_cubes_match_native_without_prime_tower() {
    let project = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_two_filaments_no_tower.3mf"
    ));
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let native = NativeCase::slice(&runner, project, "h2c-auto-flush-two-filaments-");
    assert_eq!(maps(&native.native), ["2,1", "0,0", "1,0"]);
    native.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}

#[test]
fn h2c_auto_flush_two_pla_with_filament_switcher_matches_native() {
    compare_switcher(
        "h2c-auto-flush-two-filaments-switcher-",
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_two_filaments_no_tower.3mf"
        )),
        2,
        ["2,1", "0,0", "1,0"],
    );
}

#[test]
fn h2c_auto_flush_four_pla_with_filament_switcher_matches_native() {
    compare_switcher(
        "h2c-auto-flush-four-pla-switcher-",
        FOUR_PLA_PROJECT,
        4,
        ["2,2,2,1", "0,0,0,0", "3,2,1,0"],
    );
}

#[test]
fn h2c_auto_flush_with_twelve_equivalent_nozzles_matches_native() {
    let project = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_two_filaments_no_tower.3mf"
    ));
    let update = json!({"extruder_max_nozzle_count": ["1", "12"], "prime_tower_skip_points": "0"});
    let project = super::input::settings_variant(project, update.as_object().unwrap());
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let native = NativeCase::slice(&runner, &project, "h2c-auto-flush-twelve-nozzles-");
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; extruder_max_nozzle_count = 1,12"),
        "Native must retain the custom physical nozzle counts"
    );
    assert_eq!(maps(&native.native), ["2,1", "0,0", "1,0"]);
    native.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}

#[test]
fn h2c_auto_flush_three_pla_cubes_match_native() {
    compare_cubes(
        "h2c-auto-flush-three-pla-",
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_three_pla.3mf"
        )),
        3,
    );
}

#[test]
fn h2c_auto_flush_four_pla_cubes_match_native() {
    compare_cubes("h2c-auto-flush-four-pla-", FOUR_PLA_PROJECT, 4);
}

#[test]
fn h2c_auto_flush_eight_pla_cubes_match_native() {
    compare_cubes(
        "h2c-auto-flush-eight-pla-",
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_eight_pla.3mf"
        )),
        8,
    );
}

#[test]
fn h2c_auto_flush_tpu_and_two_pla_cubes_match_native() {
    compare_cubes(
        "h2c-auto-flush-tpu-and-two-pla-",
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_tpu_and_two_pla.3mf"
        )),
        3,
    );
}

fn compare_switcher(prefix: &str, project: &[u8], filaments: usize, expected: [&str; 3]) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let update = json!({
        "compatible_process_expression_group": vec![""; filaments],
        "pellet_flow_coefficient": vec!["0.4157"; filaments],
    });
    let project = super::input::settings_variant(project, update.as_object().unwrap());
    let overrides =
        ares_core::ConfigOverrides::from_cli_json(br#"{"has_filament_switcher":"1"}"#).unwrap();
    let native = NativeCase::slice_live_with_override(
        &runner,
        &project,
        prefix,
        &["--has-filament-switcher=1"],
        overrides,
    );
    assert!(
        native
            .native
            .lines()
            .any(|line| line == "; has_filament_switcher = 1")
    );
    assert_eq!(maps(&native.native), expected);
    native.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}

fn compare_cubes(prefix: &str, project: &[u8], count: usize) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let native = NativeCase::slice(&runner, project, prefix);
    let objects = native
        .native
        .lines()
        .filter(|line| line.starts_with("; printing object cube-"))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(objects.len(), count, "Native must print every cube");
    native.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}

fn prepare(root: &Path, name: &str, source: &[u8], update: Value) -> std::path::PathBuf {
    let case = root.join(name);
    fs::create_dir_all(case.join("out")).unwrap();
    let mode = update
        .get("filament_map_mode")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let project = super::input::settings_variant(source, update.as_object().unwrap());
    let project = mode
        .as_deref()
        .map_or(project.clone(), |mode| plate_mode_variant(&project, mode));
    fs::write(case.join("input.3mf"), project).unwrap();
    fs::write(case.join("argv.txt"), ARGV.join("\n") + "\n").unwrap();
    case
}

fn plate_mode_variant(project: &[u8], mode: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        writer
            .start_file(&name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        let mut bytes = Vec::new();
        std::io::copy(&mut entry, &mut bytes).unwrap();
        if name == "Metadata/model_settings.config" {
            let from = b"value=\"Auto For Flush\"";
            let to = format!("value=\"{mode}\"");
            let mut replaced = Vec::with_capacity(bytes.len());
            let mut remaining = bytes.as_slice();
            while let Some(position) = remaining
                .windows(from.len())
                .position(|window| window == from)
            {
                replaced.extend_from_slice(&remaining[..position]);
                replaced.extend_from_slice(to.as_bytes());
                remaining = &remaining[position + from.len()..];
            }
            replaced.extend_from_slice(remaining);
            bytes = replaced;
        }
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn slice(bin: &Path, cwd: &Path, producer: &str) -> String {
    let output = Command::new(bin)
        .args(ARGV)
        .current_dir(cwd)
        .output()
        .unwrap();
    fs::write(cwd.join(format!("{producer}.stdout")), &output.stdout).unwrap();
    fs::write(cwd.join(format!("{producer}.stderr")), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "{producer} in {}: {}",
        cwd.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let gcode = cwd.join(format!("{producer}.gcode"));
    fs::rename(cwd.join("out/plate_1.gcode"), &gcode).unwrap();
    fs::read_to_string(gcode).unwrap()
}

fn maps(gcode: &str) -> [&str; 3] {
    let block = gcode.split_once("; CONFIG_BLOCK_START\n").unwrap().1;
    let block = block.split_once("; CONFIG_BLOCK_END").unwrap().0;
    ["filament_map", "filament_volume_map", "filament_nozzle_map"].map(|key| {
        block
            .lines()
            .find_map(|line| {
                let (name, value) = line.strip_prefix("; ")?.split_once(" = ")?;
                (name == key).then_some(value)
            })
            .unwrap()
    })
}
