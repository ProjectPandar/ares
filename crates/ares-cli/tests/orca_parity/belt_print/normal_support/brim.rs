use super::{Axis, extract_extrusions, fixture_on};
use crate::object_emission_cases::belt_print;

#[path = "brim/installed_support.rs"]
mod installed_support;
#[path = "brim/tilted_floor.rs"]
mod tilted_floor;
#[path = "brim/z_axis.rs"]
mod z_axis;

pub(super) const ACROSS: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const TREE_SHELF: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-tree-support/slim-shelf.3mf");
pub(super) const OUTER_BRIM: &[(&str, &str)] = &[("brim_type", "outer_only"), ("brim_width", "4")];
pub(super) const AUTO_BRIM: &[(&str, &str)] = &[("brim_type", "auto_brim"), ("brim_width", "4")];

#[test]
fn grid_support_clips_outer_brim_on_belt_copies() {
    let input = fixture_on(ACROSS, Axis::X, "0", OUTER_BRIM);
    belt_print::compare_project_with_native(
        "belt-grid-support-with-outer-brim",
        input,
        assert_clipped_brim_and_support,
    );
}

#[test]
fn snug_support_clips_outer_brim_on_belt_copies() {
    let mut settings = OUTER_BRIM.to_vec();
    settings.push(("support_style", "snug"));
    let input = fixture_on(ACROSS, Axis::X, "0", &settings);
    belt_print::compare_project_with_native("belt-snug-support-with-outer-brim", input, |gcode| {
        let support = extract_extrusions(gcode);
        assert!(!support.base.is_empty() && !support.interface.is_empty());
        let brim = Brim::observe_snug_contact(gcode);
        assert!(brim.shortened, "Native clips the brim beside Snug support");
        assert!(!brim.full_width, "Native omits the unclipped segment");
    });
}

#[test]
fn prints_grid_support_without_outer_brim() {
    let input = fixture_on(ACROSS, Axis::X, "0", &[]);
    belt_print::compare_project_with_native(
        "belt-grid-support-without-brim",
        input,
        assert_support_without_brim,
    );
}

#[test]
fn prints_outer_brim_without_grid_support() {
    let mut settings = OUTER_BRIM.to_vec();
    settings.push(("enable_support", "0"));
    let input = fixture_on(ACROSS, Axis::X, "0", &settings);
    belt_print::compare_project_with_native(
        "belt-outer-brim-without-grid-support",
        input,
        |gcode| {
            assert_unclipped_brim_without_support(gcode);
            let brim = Brim::observe_snug_contact(gcode);
            assert!(
                brim.full_width && !brim.shortened,
                "without Snug support the brim segment is unclipped"
            );
        },
    );
}

#[test]
fn grid_support_clips_outer_brim_on_one_belt_placement() {
    belt_print::compare_project_with_native(
        "belt-single-grid-support-with-outer-brim",
        single_placement(OUTER_BRIM),
        assert_clipped_brim_and_support,
    );
}

#[test]
fn prints_grid_support_without_outer_brim_on_one_belt_placement() {
    belt_print::compare_project_with_native(
        "belt-single-grid-support-without-brim",
        single_placement(&[]),
        assert_support_without_brim,
    );
}

#[test]
fn prints_outer_brim_without_grid_support_on_one_belt_placement() {
    let mut settings = OUTER_BRIM.to_vec();
    settings.push(("enable_support", "0"));
    belt_print::compare_project_with_native(
        "belt-single-outer-brim-without-grid-support",
        single_placement(&settings),
        assert_unclipped_brim_without_support,
    );
}

#[test]
fn clips_outer_brim_against_default_tree_support_on_belt_copies() {
    belt_print::compare_project_with_native(
        "belt-tree-default-support-with-outer-brim",
        tree_project("default", true),
        assert_tree_support_and_brim,
    );
}

#[test]
fn clips_outer_brim_against_slim_tree_support_on_belt_copies() {
    belt_print::compare_project_with_native(
        "belt-tree-slim-support-with-outer-brim",
        tree_project("tree_slim", true),
        assert_tree_support_and_brim,
    );
}

#[test]
fn prints_tree_support_without_outer_brim_on_belt_copies() {
    belt_print::compare_project_with_native(
        "belt-tree-support-without-outer-brim",
        tree_project("tree_slim", false),
        assert_tree_support_without_brim,
    );
}

#[test]
fn prints_outer_brim_without_tree_support_on_belt_copies() {
    belt_print::compare_project_with_native(
        "belt-outer-brim-without-tree-support",
        tree_project_without_support(),
        assert_tree_brim_without_support,
    );
}

fn tree_project(style: &str, brim: bool) -> Vec<u8> {
    belt_print::rewrite_project(TREE_SHELF, |name, bytes| match name {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(&bytes).unwrap();
            config.insert("support_style".to_owned(), serde_json::json!(style));
            config.insert("enable_support".to_owned(), serde_json::json!("1"));
            config.insert("support_type".to_owned(), serde_json::json!("tree(auto)"));
            config.insert(
                "support_on_build_plate_only".to_owned(),
                serde_json::json!("1"),
            );
            config.insert(
                "brim_type".to_owned(),
                serde_json::json!(if brim { "outer_only" } else { "no_brim" }),
            );
            config.insert(
                "brim_width".to_owned(),
                serde_json::json!(if brim { "4" } else { "0" }),
            );
            serde_json::to_vec(&config).unwrap()
        }
        "3D/3dmodel.model" => duplicate_tree_placement(bytes),
        "Metadata/model_settings.config" => duplicate_tree_instance(bytes),
        _ => bytes,
    })
}

fn tree_project_without_support() -> Vec<u8> {
    let project = tree_project("tree_slim", true);
    belt_print::rewrite_project(&project, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&bytes).unwrap();
        config.insert("enable_support".to_owned(), serde_json::json!("0"));
        serde_json::to_vec(&config).unwrap()
    })
}

fn duplicate_tree_placement(bytes: Vec<u8>) -> Vec<u8> {
    let xml = String::from_utf8(bytes).unwrap();
    let item = xml
        .lines()
        .find(|line| line.contains("<item "))
        .unwrap()
        .replace("110 146", "65 100")
        .replace("00000002-b1ec", "00000003-b1ec");
    let (build, close) = xml.rsplit_once("</build>").unwrap();
    format!("{build}{item}\n </build>{close}").into_bytes()
}

fn duplicate_tree_instance(bytes: Vec<u8>) -> Vec<u8> {
    let xml = String::from_utf8(bytes).unwrap();
    let instance = "    <model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"14\"/>\n    </model_instance>";
    assert_eq!(xml.matches(instance).count(), 1);
    let duplicate = instance
        .replace("value=\"0\"", "value=\"1\"")
        .replace("value=\"14\"", "value=\"15\"");
    xml.replacen(instance, &format!("{instance}\n{duplicate}"), 1)
        .into_bytes()
}

fn assert_tree_support_and_brim(gcode: &str) {
    assert!(positive_extrusions_for_role(gcode, "Support") > 0);
    assert!(positive_extrusions_for_role(gcode, "Brim") > 0);
}

fn assert_tree_support_without_brim(gcode: &str) {
    assert!(positive_extrusions_for_role(gcode, "Support") > 0);
    assert_eq!(positive_extrusions_for_role(gcode, "Brim"), 0);
}

fn assert_tree_brim_without_support(gcode: &str) {
    assert_eq!(positive_extrusions_for_role(gcode, "Support"), 0);
    assert!(positive_extrusions_for_role(gcode, "Brim") > 0);
}

pub(super) fn positive_extrusions_for_role(gcode: &str, expected: &str) -> usize {
    let mut role = "";
    let mut relative = false;
    let mut extruder = 0.0;
    let mut count = 0;
    for line in gcode.lines() {
        if let Some(kind) = line.strip_prefix(";TYPE:") {
            role = kind;
        }
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        let Some(command) = words.next() else {
            continue;
        };
        match command {
            "M82" | "M83" => relative = command == "M83",
            "G92" => {
                if let Some(value) = words.find_map(|word| word.strip_prefix('E')) {
                    extruder = value.parse().unwrap();
                }
            }
            "G1" if role == expected && positive_motion(words, relative, &mut extruder) => {
                count += 1;
            }
            _ => (),
        }
    }
    count
}

fn positive_motion<'a>(
    words: impl Iterator<Item = &'a str>,
    relative: bool,
    extruder: &mut f64,
) -> bool {
    let mut xyz = false;
    let mut e = None;
    for word in words {
        if word.starts_with(['X', 'Y', 'Z']) {
            xyz = true;
            continue;
        }
        let Some(value) = word.strip_prefix('E') else {
            continue;
        };
        e = value.parse::<f64>().ok();
    }
    let Some(value) = e else { return false };
    let delta = if relative { value } else { value - *extruder };
    *extruder += delta;
    delta > 0.0 && xyz
}

pub(super) fn single_placement(settings: &[(&str, &str)]) -> Vec<u8> {
    let project = fixture_on(ACROSS, Axis::X, "0", settings);
    belt_print::rewrite_project(&project, |name, bytes| {
        let (entry, second) = match name {
            "3D/3dmodel.model" => ("<item ", "65 100 0\" printable"),
            "Metadata/model_settings.config" => {
                ("<model_instance>", "key=\"instance_id\" value=\"1\"")
            }
            _ => return bytes,
        };
        let xml = String::from_utf8(bytes).unwrap();
        assert_eq!(xml.matches(entry).count(), 2);
        let one: String = xml
            .split_inclusive('\n')
            .filter(|line| !(line.contains(entry) && line.contains(second)))
            .collect();
        assert_eq!(one.matches(entry).count(), 1);
        one.into_bytes()
    })
}

fn assert_clipped_brim_and_support(gcode: &str) {
    let support = extract_extrusions(gcode);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    let brim = Brim::observe(gcode);
    assert!(brim.shortened, "Native clips a brim segment beside support");
    assert!(
        !brim.full_width,
        "Native must not print the unclipped segment"
    );
}

fn assert_support_without_brim(gcode: &str) {
    let support = extract_extrusions(gcode);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    assert!(!Brim::observe(gcode).has_motion);
}

fn assert_unclipped_brim_without_support(gcode: &str) {
    let support = extract_extrusions(gcode);
    assert!(support.base.is_empty() && support.interface.is_empty());
    let brim = Brim::observe(gcode);
    assert!(
        brim.full_width,
        "Native prints the segment with no support obstacle"
    );
    assert!(!brim.shortened);
}

#[derive(Default)]
struct Brim {
    has_motion: bool,
    full_width: bool,
    shortened: bool,
}

impl Brim {
    fn observe(gcode: &str) -> Self {
        Self::observe_contact(gcode, [49.229, 0.325, 100.567], 53.0, 52.18)
    }

    fn observe_snug_contact(gcode: &str) -> Self {
        Self::observe_contact(gcode, [49.315, 0.325, 99.719], 68.688, 52.603)
    }

    fn observe_contact(gcode: &str, start: [f64; 3], full: f64, clipped: f64) -> Self {
        let mut result = Self::default();
        let (mut role, mut relative_e) = ("", false);
        let mut xyz = [f64::NAN; 3];
        for line in gcode
            .lines()
            .take_while(|line| *line != "; CONFIG_BLOCK_START")
        {
            if let Some(kind) = line.strip_prefix(";TYPE:") {
                role = kind;
            }
            let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
            let Some(command) = words.next() else {
                continue;
            };
            match command {
                "M82" | "M83" => {
                    relative_e = command == "M83";
                    continue;
                }
                "G0" | "G1" | "G92" => (),
                _ => continue,
            }
            let old = xyz;
            let extrusion = update_position(words, &mut xyz);
            if command != "G1" || role != "Brim" || extrusion <= 0.0 || old == xyz {
                continue;
            }
            assert!(relative_e, "the fixture prints with relative E");
            result.has_motion = true;
            let segment_ends_at = |x| {
                let end = [x, start[1], start[2]];
                (old == start && xyz == end) || (xyz == start && old == end)
            };
            result.full_width |= segment_ends_at(full);
            result.shortened |= segment_ends_at(clipped);
        }
        result
    }
}

pub(super) fn update_position<'a>(words: impl Iterator<Item = &'a str>, xyz: &mut [f64; 3]) -> f64 {
    let mut extrusion = 0.0;
    for word in words {
        let (axis, value) = word.split_at(1);
        let Ok(value) = value.parse::<f64>() else {
            continue;
        };
        match axis {
            "X" => xyz[0] = value,
            "Y" => xyz[1] = value,
            "Z" => xyz[2] = value,
            "E" => extrusion = value,
            _ => (),
        }
    }
    extrusion
}
