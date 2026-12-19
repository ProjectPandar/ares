use std::path::Path;

use super::super::direct_stl_slice::{inventory, normalized_report};
use super::{
    Command, OrcaRunner, Value, artifacts, fs, json, list_arrange::stage_filament_list,
    normalized_gcode, success,
};

type Coordinates = [&'static str; 4];
const I3_SEED: Coordinates = ["1.000", "1", "250.000", "250"];
const FFF_DEFAULT: Coordinates = ["15.000", "15", "220.000", "220"];

#[test]
fn fixed_i3_mixed_defaults_to_plate_position() {
    compare("i3", Layout::Mixed, json!({}), 1, Some(I3_SEED));
}

#[test]
fn fixed_corexy_mixed_defaults_to_plate_position() {
    compare(
        "corexy",
        Layout::Mixed,
        json!({"printer_structure":"corexy"}),
        1,
        Some(["165.000", "165", "250.000", "250"]),
    );
}

#[test]
fn missing_y_seeds_both_coordinates() {
    compare(
        "x-only",
        Layout::Mixed,
        json!({"wipe_tower_x":["32"]}),
        1,
        Some(I3_SEED),
    );
}

#[test]
fn missing_x_seeds_both_coordinates() {
    compare(
        "y-only",
        Layout::Mixed,
        json!({"wipe_tower_y":["170"]}),
        1,
        Some(I3_SEED),
    );
}

#[test]
fn explicit_pair_is_preserved() {
    compare(
        "explicit",
        Layout::Mixed,
        json!({"wipe_tower_x":["32"], "wipe_tower_y":["170"]}),
        1,
        Some(["32.000", "32", "170.000", "170"]),
    );
}

#[test]
fn explicitly_supplied_defaults_are_preserved() {
    compare(
        "explicit-defaults",
        Layout::Mixed,
        json!({"wipe_tower_x":["15"], "wipe_tower_y":["220"]}),
        1,
        Some(FFF_DEFAULT),
    );
}

#[test]
fn single_color_fixed_keeps_fff_defaults() {
    compare(
        "same-color",
        Layout::SameColor,
        json!({}),
        1,
        Some(FFF_DEFAULT),
    );
}

#[test]
fn sequential_fixed_keeps_fff_defaults() {
    compare(
        "sequential",
        Layout::Sequential,
        json!({}),
        1,
        Some(FFF_DEFAULT),
    );
}

#[test]
fn arranged_mixed_keeps_tower_estimation() {
    compare("arranged", Layout::Arranged, json!({}), 1, None);
}

#[test]
fn unselected_fixed_mixed_plate_updates_only_its_vector_entry() {
    compare(
        "selected-1",
        Layout::TwoFixed,
        json!({}),
        1,
        Some(["15.000", "15,1", "220.000", "220,250"]),
    );
}

#[test]
fn selected_fixed_mixed_plate_uses_its_seeded_entry() {
    compare(
        "selected-2",
        Layout::TwoFixed,
        json!({}),
        2,
        Some(["1.000", "15,1", "250.000", "220,250"]),
    );
}

#[derive(Clone, Copy)]
enum Layout {
    Mixed,
    SameColor,
    Sequential,
    Arranged,
    TwoFixed,
}

fn compare(
    case: &str,
    layout: Layout,
    machine_patch: Value,
    selected: u32,
    coords: Option<Coordinates>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("assembly-list-fixed-tower-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (settings, filaments) = stage(&root, layout, machine_patch);
    let shared = [
        "--load-assemble-list",
        "list.json",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
    ];
    let plate = selected.to_string();
    let file = format!("plate_{selected}.gcode");
    let run = |command: &mut Command, dir: &str| {
        fs::create_dir(root.join(dir)).unwrap();
        command.current_dir(&root).args(shared);
        let output = super::run_maybe_native(command, &root, dir);
        fs::write(root.join(format!("{dir}.stderr")), &output.stderr).unwrap();
        fs::write(root.join(format!("{dir}.stdout")), &output.stdout).unwrap();
        success(output, &root);
    };
    run(
        Command::new(runner.bin()).args([
            "--slice",
            &plate,
            "--debug",
            "5",
            "--outputdir",
            "native",
        ]),
        "native",
    );
    let [native, ares] = [root.join("native"), root.join("ares")];
    let reference = normalized_gcode(&native.join(&file));
    if let Some(coords) = coords {
        assert_coordinates(&reference, coords, &root);
    }
    run(
        Command::new(env!("CARGO_BIN_EXE_ares")).args([
            "slice",
            "--plate",
            &plate,
            "-o",
            &format!("ares/{file}"),
        ]),
        "ares",
    );
    for dir in [&native, &ares] {
        assert_eq!(inventory(dir), [file.as_str(), "result.json"], "{dir:?}");
    }
    assert_eq!(
        normalized_report(&ares),
        normalized_report(&native),
        "{root:?}"
    );
    assert!(
        normalized_gcode(&ares.join(&file)) == reference,
        "G-code differs at {root:?}"
    );
}

fn stage(root: &Path, layout: Layout, machine_patch: Value) -> (String, String) {
    let sequence = if matches!(layout, Layout::Sequential) {
        "by object"
    } else {
        "by layer"
    };
    let second_filament = if matches!(layout, Layout::SameColor) {
        1
    } else {
        2
    };
    let (settings, filaments) = stage_filament_list(
        root,
        matches!(layout, Layout::Arranged),
        sequence,
        second_filament,
    );
    let (machine_path, _) = settings.split_once(';').unwrap();
    let mut machine: Value = serde_json::from_slice(&fs::read(machine_path).unwrap()).unwrap();
    machine
        .as_object_mut()
        .unwrap()
        .extend(machine_patch.as_object().unwrap().clone());
    fs::write(machine_path, machine.to_string()).unwrap();
    if matches!(layout, Layout::TwoFixed) {
        let path = root.join("list.json");
        let list: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let mixed = list["plates"][0].clone();
        let mut control = mixed.clone();
        control["plate_name"] = json!("Same color");
        control["objects"][1]["filaments"] = json!([1]);
        fs::write(path, json!({"plates":[control, mixed]}).to_string()).unwrap();
    }
    (settings, filaments)
}

fn assert_coordinates(gcode: &[u8], expected: Coordinates, root: &Path) {
    let coordinates = std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .filter_map(|line| {
            line.strip_prefix("; wipe_tower_x = ")
                .or_else(|| line.strip_prefix("; wipe_tower_y = "))
        })
        .collect::<Vec<_>>();
    assert_eq!(coordinates, expected, "{root:?}");
}
