use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::json;

use super::super::input::settings_variant;
use super::{NativeCase, OrcaRunner, maps};

const CONTROL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-static-flush-mixed-slot/control.3mf"
));
const UNUSED: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-static-flush-mixed-slot/unused-mixed.3mf"
));
const ACTIVE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-static-flush-mixed-slot/active-mixed.3mf"
));
fn native_case(project: &[u8], label: &str) -> NativeCase {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice_live(&runner, project, label);
    assert!(
        case.native
            .contains("\n; filament_map_mode = Auto For Flush\n")
    );
    case
}

#[test]
fn no_mixed_slot_matches_native() {
    let case = native_case(CONTROL, "h2c-mixed-control-");
    assert_eq!(maps(&case.native), ["2,1", "0,0", "1,0"]);
    assert_eq!(half_height_records(&case.native), 0);
    case.compare(GenerationMetadata::default());
}

#[test]
fn unused_mixed_slot_matches_native() {
    let case = native_case(UNUSED, "h2c-mixed-unused-");
    assert_eq!(maps(&case.native), ["2,1,1", "0,0,0", "1,0,1"]);
    assert_eq!(half_height_records(&case.native), 0);
    case.compare(GenerationMetadata::default());
}

#[test]
fn active_mixed_slot_matches_native() {
    let case = native_case(ACTIVE, "h2c-mixed-active-");
    assert_eq!(maps(&case.native), ["2,1,1", "0,0,0", "1,0,1"]);
    assert_eq!(half_height_records(&case.native), 0);
    assert_physical_mix_usage(&case.native);
    case.compare(GenerationMetadata::default());
}

#[test]
fn by_object_active_mixed_slot_matches_native() {
    let project = spaced_by_object_project();
    let case = native_case(&project, "h2c-mixed-by-object-active-");
    assert_eq!(maps(&case.native), ["2,1,1", "0,0,0", "1,0,1"]);
    assert_eq!(half_height_records(&case.native), 0);
    case.compare(GenerationMetadata::default());
}

fn spaced_by_object_project() -> Vec<u8> {
    let update = json!({"print_sequence": "by object"});
    let settings = settings_variant(ACTIVE, update.as_object().unwrap());
    let mut source = zip::ZipArchive::new(Cursor::new(settings)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let replacements: &[(&str, &str)] = match member.name() {
            "3D/3dmodel.model" => &[("115.4 166 5", "65 100 5"), ("115.4 154 5", "250 225 5")],
            "Metadata/model_settings.config" => &[
                ("1 115.40000000000001 154 5", "1 250 225 5"),
                ("1 115.40000000000001 166 5", "1 65 100 5"),
            ],
            _ => &[],
        };
        if replacements.is_empty() {
            output.raw_copy_file(member).unwrap();
            continue;
        }
        let mut text = String::new();
        member.read_to_string(&mut text).unwrap();
        output
            .start_file(member.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        for (from, to) in replacements {
            assert!(text.contains(from), "{from}");
            text = text.replace(from, to);
        }
        output.write_all(text.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn sublayers_on_without_mixed_slots_match_native() {
    let case = native_sublayer_case(CONTROL, "h2c-mixed-sublayers-no-mix-");
    assert_eq!(maps(&case.native), ["2,1", "0,0", "1,0"]);
    assert_eq!(half_height_records(&case.native), 0);
    case.compare(GenerationMetadata::default());
}

#[test]
fn sublayers_on_with_unused_mixed_slot_match_native() {
    let case = native_sublayer_case(UNUSED, "h2c-mixed-sublayers-unused-");
    assert_eq!(maps(&case.native), ["2,1,1", "0,0,0", "1,0,1"]);
    assert_eq!(half_height_records(&case.native), 0);
    case.compare(GenerationMetadata::default());
}

#[test]
fn active_fixed_sublayers_match_native() {
    let case = native_sublayer_case(ACTIVE, "h2c-mixed-sublayers-active-");
    assert_eq!(maps(&case.native), ["2,1,1", "0,0,0", "1,0,1"]);
    assert_eq!(half_height_records(&case.native), 64);
    assert!(case.native.contains("\nG1 Z.45\n"));
    assert_physical_mix_usage(&case.native);
    case.compare(GenerationMetadata::default());
}

#[test]
fn active_gradient_sublayers_match_native() {
    let case = native_gradient_case("1", "h2c-mixed-sublayers-gradient-on-");
    let heights = gradient_split_heights(&case.native).collect::<Vec<_>>();
    assert_eq!(heights.len(), 64);
    assert!(heights.windows(2).any(|pair| pair[0] != pair[1]));
    case.compare(GenerationMetadata::default());
}

#[test]
fn active_gradient_without_sublayers_matches_native() {
    let case = native_gradient_case("0", "h2c-mixed-sublayers-gradient-off-");
    assert_eq!(gradient_split_heights(&case.native).count(), 0);
    case.compare(GenerationMetadata::default());
}

#[test]
fn tower_with_active_gradient_sublayers_matches_native() {
    let case = native_tower_case("1", "1", "h2c-mixed-tower-gradient-split-");
    let heights = gradient_split_heights(&case.native).collect::<Vec<_>>();
    assert_eq!(heights.len(), 64);
    assert!(heights.windows(2).any(|pair| pair[0] != pair[1]));
    case.compare(GenerationMetadata::default());
}

#[test]
fn tower_with_active_fixed_sublayers_matches_native() {
    let case = native_tower_case("0", "1", "h2c-mixed-tower-fixed-split-");
    assert_eq!(half_height_records(&case.native), 64);
    case.compare(GenerationMetadata::default());
}

#[test]
fn tower_with_active_gradient_without_sublayers_matches_native() {
    let case = native_tower_case("1", "0", "h2c-mixed-tower-gradient-whole-");
    assert_eq!(gradient_split_heights(&case.native).count(), 0);
    case.compare(GenerationMetadata::default());
}

fn native_tower_case(gradient: &str, sublayers: &str, label: &str) -> NativeCase {
    let update = json!({
        "enable_prime_tower": "1",
        "prime_tower_skip_points": "1",
        "enable_mixed_color_sublayer": sublayers,
        "filament_mixed_gradient": ["0", "0", gradient],
        "filament_mixed_gradient_range": ["", "", "0.9000,0.1000"],
        "change_filament_gcode": concat!(
            "T[next_extruder]\n",
            "G1 X{wipe_tower_wait_pos_x} Y{wipe_tower_wait_pos_y} F12000 ; tower return XY\n"
        ),
    });
    let project = settings_variant(ACTIVE, update.as_object().unwrap());
    let case = native_case(&project, label);
    assert!(case.native.contains("\n; FEATURE: Prime tower\n"));
    let mut changes = case
        .native
        .split("\n; CP TOOLCHANGE START\n")
        .skip(1)
        .peekable();
    assert!(changes.peek().is_some());
    for change in changes {
        let wipe = change.split_once("\n; CP_TOOLCHANGE_WIPE ").unwrap().0;
        assert!(wipe.lines().any(|line| {
            line.starts_with("G1 X") && line.contains(" Y") && line.ends_with(" ; tower return XY")
        }));
    }
    assert_eq!(maps(&case.native), ["2,1,1", "0,0,0", "1,0,1"]);
    assert_physical_mix_usage(&case.native);
    case
}

fn native_gradient_case(sublayers: &str, label: &str) -> NativeCase {
    let update = json!({
        "enable_mixed_color_sublayer": sublayers,
        "filament_mixed_gradient": ["0", "0", "1"],
        "filament_mixed_gradient_range": ["", "", "0.9000,0.1000"],
    });
    let project = settings_variant(ACTIVE, update.as_object().unwrap());
    let case = native_case(&project, label);
    assert_eq!(maps(&case.native), ["2,1,1", "0,0,0", "1,0,1"]);
    assert_physical_mix_usage(&case.native);
    case
}

fn gradient_split_heights(gcode: &str) -> impl Iterator<Item = f64> + '_ {
    gcode
        .lines()
        .filter_map(|line| line.strip_prefix("; LAYER_HEIGHT: "))
        .map(|height| height.parse::<f64>().unwrap())
        .filter(|&height| height > 0.0 && height < 0.299)
}

fn native_sublayer_case(project: &[u8], label: &str) -> NativeCase {
    let update = json!({"enable_mixed_color_sublayer": "1"});
    let project = settings_variant(project, update.as_object().unwrap());
    let case = native_case(&project, label);
    assert!(
        case.native
            .contains("\n; enable_mixed_color_sublayer = 1\n")
    );
    case
}

fn half_height_records(gcode: &str) -> usize {
    gcode
        .lines()
        .filter(|line| *line == "; LAYER_HEIGHT: 0.15")
        .count()
}

#[test]
fn active_mixed_slot_propagates_printable_area_to_both_components() {
    let project = mixed_cube_in_left_only_area();
    let case = native_case(&project, "h2c-mixed-left-only-");
    assert_eq!(maps(&case.native), ["1,1,1", "0,0,0", "0,0,1"]);
    assert_physical_mix_usage(&case.native);
    case.compare(GenerationMetadata::default());
}

fn assert_physical_mix_usage(gcode: &str) {
    let used = gcode
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .unwrap();
    let used = used
        .split(", ")
        .map(|value| value.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
    assert!(matches!(used.as_slice(), [a, b, c] if *a > 0.0 && *b > 0.0 && *c == 0.0));
}

fn mixed_cube_in_left_only_area() -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(ACTIVE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let from = match member.name() {
            "3D/3dmodel.model" => "115.4 166 5",
            "Metadata/model_settings.config" => "115.40000000000001 166 5",
            _ => {
                output.raw_copy_file(member).unwrap();
                continue;
            }
        };
        let mut text = String::new();
        member.read_to_string(&mut text).unwrap();
        assert_eq!(text.matches(from).count(), 1);
        output
            .start_file(member.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(text.replace(from, "15 166 5").as_bytes())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}
