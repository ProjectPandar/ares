use serde_json::{Map, Value, json};

use crate::object_emission_cases::belt_print;

const BELT_ONE: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/across.3mf");
const BELT_TWO: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/independent-heads-standard.3mf");
const NORMAL_ONE: &[u8] =
    include_bytes!("../../../../../tests/parity/gated-role-flow/box-unit.3mf");
const NORMAL_TWO: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");

const BELT_REMAPS: &[(&str, &str, &str)] = &[
    ("rev_x", "neg_y", "pos_y"),
    ("rev_x", "pos_z", "neg_z"),
    ("pos_x", "rev_y", "pos_z"),
    ("pos_y", "pos_x", "pos_z"),
];
const NORMAL_REMAPS: &[(&str, &str, &str)] =
    &[("rev_x", "neg_y", "pos_y"), ("pos_y", "pos_x", "pos_z")];

fn edited(base: &[u8], (x, y, z): (&str, &str, &str), expand: bool) -> Vec<u8> {
    belt_print::rewrite_project(base, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        config.insert("gcode_remap_x".into(), json!(x));
        config.insert("gcode_remap_y".into(), json!(y));
        config.insert("gcode_remap_z".into(), json!(z));
        if expand {
            config.insert(
                "printable_area".into(),
                json!(["-500x-500", "500x-500", "500x500", "-500x500"]),
            );
            config.insert("printable_height".into(), json!("1000"));
            config.insert("bed_exclude_area".into(), json!([]));
        }
        serde_json::to_vec(&config).unwrap()
    })
}

fn compare(fixture: &str, base: &[u8], expand: bool, remaps: &[(&str, &str, &str)]) {
    for &remap in remaps {
        let label = format!("remap-time-{fixture}-{}-{}-{}", remap.0, remap.1, remap.2);
        belt_print::compare_project_with_native(&label, edited(base, remap, expand), |_| {});
    }
}

#[test]
fn remap_time_belt_one_filament() {
    compare("belt-one", BELT_ONE, true, BELT_REMAPS);
}

#[test]
fn remap_time_belt_two_filaments() {
    compare("belt-two", BELT_TWO, true, BELT_REMAPS);
}

#[test]
fn remap_time_normal_one_filament() {
    compare("normal-one", NORMAL_ONE, false, NORMAL_REMAPS);
}

#[test]
fn remap_time_normal_two_filaments() {
    compare("normal-two", NORMAL_TWO, false, NORMAL_REMAPS);
}
