use std::{collections::BTreeSet, fs};

use serde_json::{Map, Value, json};

use super::{SETTINGS, assert_whole, rewrite_archive, slice_pair};
use crate::{
    OrcaRunner, artifacts,
    presets::VendorProfiles,
    runner::{CaseInputs, application::settings, repo_root},
    select_printer,
};

#[test]
fn stock_indx_slices_one_tool_on_four_docks() {
    check("indx-four-dock-one-tool", 4, &[1], false);
}

#[test]
fn stock_indx_slices_one_tool_on_eight_docks() {
    check("indx-eight-dock-one-tool", 8, &[1], false);
}

#[test]
fn stock_indx_changes_tools_without_a_prime_tower() {
    check("indx-four-dock-tower-disabled", 4, &[1, 2], false);
}

#[test]
fn stock_indx_changes_tools_with_a_prime_tower() {
    check("indx-four-dock-tower-enabled", 4, &[1, 2], true);
}

#[test]
fn stock_indx_deposits_on_five_tools_with_a_manual_map() {
    check("indx-eight-dock-five-tools", 8, &[1, 2, 3, 4, 8], false);
}

fn check(label: &str, docks: usize, physical_map: &[u32], tower: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let root = repo.join("OrcaSlicer/resources/profiles");
    let profiles = VendorProfiles::load(&root, "Prusa").unwrap();
    let printer = format!("Prusa CORE One INDX {docks}T HF 0.4 nozzle");
    let selection = select_printer(&profiles, "Prusa", &printer).unwrap();
    let mut machine = profiles.machine(&selection.printer).unwrap();
    let process = profiles.process(&selection.process).unwrap();
    let filament_name = &selection.filaments[0];
    let mut pla = profiles.filament(filament_name).unwrap();
    let leaf: Value = serde_json::from_slice(
        &fs::read(root.join(format!("Prusa/filament/{filament_name}.json"))).unwrap(),
    )
    .unwrap();
    pla.insert(
        "filament_extruder_variant".into(),
        leaf["filament_extruder_variant"].clone(),
    );
    pla.insert("filament_is_support".into(), json!(["0"]));
    let filaments = ["#F2754E", "#0000FF", "#27AE60", "#FFFF00", "#FF00FF"]
        .into_iter()
        .take(physical_map.len())
        .map(|colour| {
            let mut filament = pla.clone();
            filament.insert("filament_colour".into(), json!([colour]));
            filament
        })
        .collect::<Vec<_>>();
    // Resolve the stock variant for every dock before Native composes the project.
    machine.insert("extruder_type".into(), json!(vec!["Direct Drive"; docks]));
    machine.insert(
        "nozzle_volume_type".into(),
        machine["default_nozzle_volume_type"].clone(),
    );
    let dir = tempfile::tempdir_in(artifacts::root_from_env().unwrap()).unwrap();
    let logical_slots = (1..=u32::try_from(filaments.len()).unwrap()).collect::<Vec<_>>();
    let models = logical_slots
        .iter()
        .map(|slot| {
            let path = dir.path().join(format!("cube{slot}.stl"));
            fs::copy(repo.join("tests/parity/cube10.stl"), &path).unwrap();
            path
        })
        .collect::<Vec<_>>();
    let export_label = format!("indx-{docks}-docks-{}-cubes", models.len());
    let export = runner
        .export_case_multi(
            &CaseInputs {
                label: &export_label,
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &Map::new(),
            &models.iter().map(|path| path.as_path()).collect::<Vec<_>>(),
            &logical_slots,
        )
        .unwrap();
    let project = bind_project(&export.project, physical_map, docks, tower);
    let saved = settings(&project).unwrap();
    for key in [
        "machine_start_gcode",
        "before_layer_change_gcode",
        "layer_change_gcode",
        "change_filament_gcode",
        "machine_end_gcode",
    ] {
        assert_eq!(saved[key], machine[key], "{key}");
    }
    assert_eq!(saved["extruder_type"], machine["extruder_type"]);
    assert_eq!(saved["nozzle_volume_type"], machine["nozzle_volume_type"]);
    assert_eq!(saved["use_relative_e_distances"], "1");
    let volumes = saved["nozzle_volume_type"]
        .as_array()
        .unwrap()
        .iter()
        .map(|volume| volume.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(",");
    let pair = slice_pair(
        &runner,
        label,
        &project,
        &["--nozzle-volume-type".into(), volumes],
    );
    let native = std::str::from_utf8(pair[0].successful_gcode()).unwrap();
    assert_eq!(
        wall_tools(native),
        logical_slots
            .iter()
            .map(|slot| slot - 1)
            .collect::<BTreeSet<_>>(),
        "{:?}",
        pair[0].directory,
    );
    assert_eq!(
        native.lines().any(|line| line == ";TYPE:Prime tower"),
        tower
    );
    assert_whole(&pair);
}

fn bind_project(project: &[u8], physical_map: &[u32], docks: usize, tower: bool) -> Vec<u8> {
    let map = physical_map.iter().map(u32::to_string).collect::<Vec<_>>();
    rewrite_archive(project, |name, bytes| match name {
        SETTINGS => {
            let mut saved: Value = serde_json::from_slice(bytes).unwrap();
            saved["filament_map_mode"] = json!("Manual");
            saved["filament_map"] = json!(map);
            saved["enable_prime_tower"] = json!(if tower { "1" } else { "0" });
            if map.len() > 2 {
                let allowed = ((1u32 << docks) - 1).to_string();
                saved["filament_printable"] = json!(vec![allowed; map.len()]);
            }
            *bytes = serde_json::to_vec(&saved).unwrap();
        }
        "Metadata/model_settings.config" => {
            let xml = std::str::from_utf8(bytes).unwrap();
            let (prefix, plate) = xml.split_once("<plate>").unwrap();
            let mode = plate_metadata(plate, "filament_map_mode", "Manual");
            let plate = plate_metadata(&mode, "filament_maps", &map.join(" "));
            *bytes = format!("{prefix}<plate>{plate}").into_bytes();
        }
        _ => {}
    })
}

fn plate_metadata(plate: &str, key: &str, value: &str) -> String {
    let start = format!("<metadata key=\"{key}\" value=\"");
    let new = format!("{start}{value}\"");
    match plate.split_once(&start) {
        Some((prefix, tail)) => format!("{prefix}{new}{}", tail.split_once('"').unwrap().1),
        None => format!("\n    {new}/>{plate}"),
    }
}

fn wall_tools(gcode: &str) -> BTreeSet<u32> {
    let mut tools = BTreeSet::new();
    let mut tool = None;
    let mut wall = false;
    for line in gcode.lines() {
        if let Some(role) = line.strip_prefix(";TYPE:") {
            wall = matches!(role.trim(), "Inner wall" | "Outer wall");
        }
        let mut words = line.split(';').next().unwrap().split_whitespace();
        let Some(command) = words.next() else {
            continue;
        };
        if let Some(next) = command.strip_prefix('T').and_then(|id| id.parse().ok()) {
            tool = Some(next);
        }
        let Some(tool) = tool.filter(|_| wall && command == "G1") else {
            continue;
        };
        let (mut xy, mut positive_e) = (false, false);
        for word in words {
            match word.as_bytes()[0] {
                b'X' | b'Y' => xy = true,
                b'E' => positive_e = word[1..].parse::<f64>().unwrap() > 0.0,
                _ => {}
            }
        }
        if xy && positive_e {
            tools.insert(tool);
        }
    }
    tools
}
