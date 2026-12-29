use std::fs;

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};

use super::{
    CaseInputs, OrcaRunner, application, native_api_cli::NativeCase,
    profile_entry::plater_archive::rewrite_archive, repo_root, stages,
};
use crate::presets::VendorProfiles;

const MIXED: &str = "0.4+0.6";
const MANUAL_MODE: &str = "<metadata key=\"filament_map_mode\" value=\"Manual\"";
const AUTO_MODE: &str = "<metadata key=\"filament_map_mode\" value=\"Auto For Flush\"";

pub(super) fn export(runner: &OrcaRunner, variant: &str, slots: &[u32]) -> Vec<u8> {
    let root = repo_root();
    let profiles =
        VendorProfiles::load(&root.join("OrcaSlicer/resources/profiles"), "Snapmaker").unwrap();
    let printer = format!("Snapmaker U1 ({variant} nozzle)");
    let selection = crate::select_printer(&profiles, "Snapmaker", &printer).unwrap();
    let machine = profiles.machine(&printer).unwrap();
    let process = profiles.process(&selection.process).unwrap();
    let filament = profiles.filament(&selection.filaments[0]).unwrap();
    let mut filaments = vec![filament.clone()];
    if !slots.is_empty() {
        filaments.extend(
            ["#0000FF", "#00FF00"]
                .into_iter()
                .take(slots[1] as usize - 1)
                .map(|color| {
                    let mut slot = filament.clone();
                    slot.insert("filament_colour".to_owned(), json!([color]));
                    slot
                }),
        );
    }
    let inputs = CaseInputs {
        label: &printer,
        machine: &machine,
        process: &process,
        filaments: &filaments,
    };
    let primary = root.join("tests/parity/cube10.stl");
    let mut secondary = root.join("tests/parity/cube08.stl");
    let mut overrides = Map::new();
    if variant == MIXED {
        overrides.insert("bridge_line_width".to_owned(), json!("0.4"));
        let mesh = fs::read_to_string(&secondary)
            .unwrap()
            .replace("0.4", "4.0");
        secondary = runner.work_dir().join("cube8mm.stl");
        fs::write(&secondary, mesh).unwrap();
    }
    if slots.is_empty() {
        runner.export_case(&inputs, &overrides, &primary)
    } else {
        runner.export_case_multi(&inputs, &overrides, &[&primary, &secondary], slots)
    }
    .unwrap()
    .project
}

pub(super) fn configure(project: &[u8], slots: &[u32]) -> Vec<u8> {
    rewrite_archive(project, |name, text| match name {
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            // 2.5.5 Snapmaker profile fdm_U1.json:249 sets default_bed_type Textured PEI Plate.
            assert_eq!(settings["curr_bed_type"], "Textured PEI Plate");
            settings["curr_bed_type"] = json!("High Temp Plate");
            if let Some(&last) = slots.last() {
                settings["filament_map_mode"] = json!("Manual");
                settings["filament_map"] =
                    json!((1..=last).map(|n| n.to_string()).collect::<Vec<_>>());
                if last == 3 {
                    // PrintConfig.cpp:3597–3605 and OrcaSlicer.cpp:6891–6907.
                    settings["filament_printable"][2] = json!("7");
                }
            }
            Some(serde_json::to_string(&settings).unwrap())
        }
        "Metadata/model_settings.config" if !slots.is_empty() => {
            assert!(text.contains(AUTO_MODE));
            Some(text.replace(AUTO_MODE, MANUAL_MODE))
        }
        _ => None,
    })
}

fn active_outer_walls(gcode: &str) -> Vec<(u32, f64)> {
    let mut current_tool = 0;
    let mut outer_wall = false;
    let mut width = 0.0;
    let mut extrusions = Vec::new();
    for line in gcode.lines() {
        if let Some(tool) = line
            .strip_prefix('T')
            .and_then(|line| line.split([';', ' ']).next().unwrap().parse::<u32>().ok())
        {
            current_tool = tool;
        }
        if let Some(role) = line.strip_prefix(";TYPE:") {
            outer_wall = role == "Outer wall";
        }
        if let Some(value) = line.strip_prefix(";WIDTH:") {
            width = value.parse().unwrap();
        }
        if outer_wall
            && matches!(
                line.split_ascii_whitespace().next(),
                Some("G1" | "G2" | "G3")
            )
        {
            let has_xy = line
                .split_ascii_whitespace()
                .any(|word| word.starts_with(['X', 'Y']));
            let extrudes = line.split_ascii_whitespace().any(|word| {
                word.strip_prefix('E')
                    .and_then(|value| value.parse::<f64>().ok())
                    .is_some_and(|e| e > 0.0)
            });
            if has_xy && extrudes {
                extrusions.push((current_tool, width));
            }
        }
    }
    extrusions
}

fn compare(variant: &str, slots: &[u32]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = configure(&export(&runner, variant, slots), slots);
    let label = format!("snapmaker-u1-{variant}-{}-", slots.len().max(1));
    let case = NativeCase::slice_live(&runner, &project, &label);
    let outer_walls = active_outer_walls(&case.native);
    let active = outer_walls
        .iter()
        .map(|(tool, _)| *tool)
        .collect::<std::collections::BTreeSet<_>>();
    let expected: &[u32] = match slots {
        [] => &[0],
        [1, 2] => &[0, 1],
        [1, 3] => &[0, 2],
        _ => unreachable!(),
    };
    assert!(
        active.iter().copied().eq(expected.iter().copied()),
        "{:?}",
        case.root
    );
    if variant == MIXED {
        for (tool, width) in [(0, 0.42), (2, 0.63)] {
            assert!(
                outer_walls
                    .iter()
                    .any(|&(id, actual)| id == tool && (actual - width).abs() < 0.00001),
                "T{tool} must extrude a {width} mm outer wall: {:?}",
                case.root
            );
        }
    }
    case.compare(GenerationMetadata::default());
}

#[test]
fn u1_02_single_tool_matches_stock_process() {
    compare("0.2", &[]);
}

#[test]
fn u1_06_single_tool_matches_stock_process() {
    compare("0.6", &[]);
}

#[test]
fn u1_08_single_tool_matches_stock_process() {
    compare("0.8", &[]);
}

#[test]
fn u1_02_slices_both_assigned_objects() {
    compare("0.2", &[1, 2]);
}

#[test]
fn u1_06_slices_both_assigned_objects() {
    compare("0.6", &[1, 2]);
}

#[test]
fn u1_08_slices_both_assigned_objects() {
    compare("0.8", &[1, 2]);
}

#[test]
fn u1_mixed_slices_outer_walls_at_both_nozzle_sizes() {
    compare(MIXED, &[1, 3]);
}

#[test]
fn u1_default_bed_accepts_used_filament() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    // 2.5.5 Snapmaker profile fdm_U1.json:249 defaults to Textured PEI Plate,
    // which supports the used filament, so the stock slice succeeds.
    let project = export(&runner, "0.2", &[]);
    let root = tempfile::Builder::new()
        .prefix("snapmaker-u1-default-bed-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("default-bed.3mf");
    let native_dir = root.join("native");
    let ares = root.join("ares.gcode");
    fs::create_dir(&native_dir).unwrap();
    fs::write(&input, project).unwrap();
    stages::run_live(
        runner.bin(),
        [
            "--slice",
            "0",
            "--outputdir",
            native_dir.to_str().unwrap(),
            input.to_str().unwrap(),
        ]
        .map(str::to_owned),
        stages::Stage::Slice,
        &root,
    )
    .unwrap();
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&ares)
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(cli.status.code(), Some(0), "{root:?}");
    assert_eq!(cli.stderr, b"", "{root:?}");
    let native_gcode = fs::read(native_dir.join("plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(&ares).unwrap();
    crate::golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|error| panic!("{error}; {root:?}"));
}
#[test]
fn u1_two_filament_variant_fan_columns_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), "Snapmaker").unwrap();
    let printer = "Snapmaker U1 (0.4 nozzle)";
    let machine = profiles.machine(printer).unwrap();
    let process = profiles
        .process("0.20 Standard @Snapmaker U1 (0.4 nozzle)")
        .unwrap();
    let filaments = [
        profiles.filament("Snapmaker PLA Silk @U1").unwrap(),
        profiles
            .filament("Snapmaker PLA Glow @U1 0.4 nozzle")
            .unwrap(),
    ];
    let inputs = CaseInputs {
        label: printer,
        machine: &machine,
        process: &process,
        filaments: &filaments,
    };
    let primary = repo.join("tests/parity/cube10.stl");
    let secondary = repo.join("tests/parity/cube08.stl");
    let base = runner
        .export_case_multi(&inputs, &Map::new(), &[&primary, &secondary], &[1, 2])
        .unwrap()
        .project;
    let configured = configure(&base, &[1, 2]);
    let project = rewrite_archive(&configured, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["machine_start_gcode"] =
            json!("G28\n;A {max_additional_fan} {is_extruder_used[0]} {is_extruder_used[1]}");
        settings["layer_change_gcode"] =
            json!(";B {layer_num} {max_additional_fan} {is_extruder_used[1]}");
        settings["before_layer_change_gcode"] = json!(";C {max_additional_fan}\nG92 E0");
        settings["machine_end_gcode"] = json!(";D {max_additional_fan} {is_extruder_used[1]}");
        Some(serde_json::to_string(&settings).unwrap())
    });
    let case = NativeCase::slice_live(&runner, &project, "snapmaker-u1-variant-fan-");
    for line in [";A 80 true true", ";B 0 80 true", ";C 80", ";D 80 true"] {
        assert!(
            case.native.lines().any(|actual| actual == line),
            "Native missing {line}: {:?}",
            case.root
        );
    }
    case.compare(GenerationMetadata::default());
}
