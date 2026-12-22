//! Public parity for the first Type1 tower footprint and entry.
use crate::{
    OrcaRunner,
    runner::{change_script, native_api_cli::NativeCase},
};
use ares_core::GenerationMetadata;
use std::{
    io::{Cursor, Write},
    path::Path,
};

const X2D: &[u8] = include_bytes!(
    "../../../../tests/parity/filament-group-flush-restriction-pairs/x2d_pla_both_heads_reach_models.3mf"
);

fn enable_tower(narrower: bool) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(X2D)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            output
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            let mut config: serde_json::Value = serde_json::from_reader(entry).unwrap();
            assert_eq!(config["enable_prime_tower"], "0");
            config["enable_prime_tower"] = serde_json::json!("1");
            if narrower {
                assert_eq!(config["prime_tower_width"], "35");
                config["prime_tower_width"] = serde_json::json!("33");
            }
            output
                .write_all(&serde_json::to_vec(&config).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[derive(Debug, PartialEq, Eq)]
struct Footprint<'a> {
    bed_leveling_rectangle: Vec<&'a str>,
    outer_wall: Vec<Vec<&'a str>>,
}

fn footprint(gcode: &str) -> Footprint<'_> {
    let rectangle = gcode
        .lines()
        .map(str::trim_start)
        .find(|line| line.starts_with("G29 A1 X"))
        .expect("G-code contains the bed-leveling rectangle");
    let before_change = gcode
        .split_once("\n; CP TOOLCHANGE START\n")
        .expect("Type1 tower has a tool change")
        .0;
    let (_, wall) = before_change
        .split_once("\n; WIPE_TOWER_START\n")
        .expect("Type1 first-layer wall precedes the first tool change");
    let (wall, _) = wall
        .split_once("\n; WIPE_TOWER_END\n")
        .expect("Type1 first-layer wall section is complete");
    let outer_wall = wall
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_ascii_whitespace();
            let command = fields.next()?;
            if !matches!(command, "G1" | "G2" | "G3") {
                return None;
            }
            let mut coordinates = vec![command];
            coordinates.extend(fields.filter(|field| field.starts_with(['X', 'Y', 'I', 'J'])));
            (coordinates.len() > 1).then_some(coordinates)
        })
        .collect::<Vec<_>>();
    assert!(
        !outer_wall.is_empty(),
        "first-layer wall contains positioning moves"
    );
    assert!(
        outer_wall.iter().any(|movement| movement[0] != "G1"),
        "rib outer wall contains arcs"
    );
    Footprint {
        bed_leveling_rectangle: rectangle.split_ascii_whitespace().collect(),
        outer_wall,
    }
}

fn check(narrower: bool, prefix: &str, compare: fn(&str, &str, &str, &Path)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = change_script::replace_change_filament(
        &enable_tower(narrower),
        "G1 Y256 F18000",
        "G1 X0 Y256 F18000",
    );
    let case = NativeCase::slice(&runner, &input, prefix);
    let (api, cli) = case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
    for (producer, output) in [
        ("API", std::str::from_utf8(&api).unwrap()),
        ("CLI", std::str::from_utf8(&cli).unwrap()),
    ] {
        compare(&case.native, output, producer, &case.root);
    }
}

fn compare_footprint(native: &str, output: &str, producer: &str, root: &Path) {
    let expected = footprint(native);
    let observed = footprint(output);
    assert_eq!(
        expected.bed_leveling_rectangle, observed.bed_leveling_rectangle,
        "{producer} Type1 bed-leveling rectangle at {root:?}"
    );
    assert_eq!(
        expected.outer_wall, observed.outer_wall,
        "{producer} Type1 first-layer outer-wall coordinates at {root:?}"
    );
}

fn tower_entry(gcode: &str) -> &str {
    let (before_tower, _) = gcode
        .split_once("\n; WIPE_TOWER_START\n")
        .expect("first Type1 tower start");
    before_tower
        .rsplit_once("\n; WIPE_END\n")
        .expect("last model wipe before the tower entry")
        .1
}

fn compare_entry(native: &str, output: &str, producer: &str, root: &Path) {
    const FIRST_LAYER_START: &str = "; object ids of layer 1 start: ";
    const FIRST_LAYER_END: &str = "; object ids of this layer1 end: ";
    let expected = tower_entry(native);
    assert!(expected.contains(FIRST_LAYER_START) && expected.contains(FIRST_LAYER_END));
    assert_eq!(
        expected,
        tower_entry(output),
        "{producer} first Type1 tower-entry sequence at {root:?}"
    );
    for marker in [FIRST_LAYER_START, FIRST_LAYER_END] {
        assert_eq!(
            output.matches(marker).count(),
            1,
            "{producer} first-layer mask must not repeat at {root:?}"
        );
    }
}

#[test]
fn type1_planned_footprint_uses_category_nozzle_gap() {
    check(
        false,
        "type1-cross-head-category-nozzle-gap-",
        compare_footprint,
    );
}

#[test]
fn type1_planned_footprint_uses_replan_nozzle_opening() {
    check(true, "type1-cross-head-replan-opening-", compare_footprint);
}

#[test]
fn type1_tower_entry_places_the_layer_mask_before_travel() {
    check(false, "type1-cross-head-tower-entry-", compare_entry);
}

#[test]
fn type1_narrow_tower_entry_places_the_layer_mask_before_travel() {
    check(true, "type1-cross-head-narrow-tower-entry-", compare_entry);
}
