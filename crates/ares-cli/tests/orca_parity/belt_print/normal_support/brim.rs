use super::{Axis, extract_extrusions, fixture_on};
use crate::object_emission_cases::belt_print;

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const OUTER_BRIM: &[(&str, &str)] = &[("brim_type", "outer_only"), ("brim_width", "4")];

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
        assert_unclipped_brim_without_support,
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

fn single_placement(settings: &[(&str, &str)]) -> Vec<u8> {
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
            let start = [49.229, 0.325, 100.567];
            let segment_ends_at = |x| {
                let end = [x, start[1], start[2]];
                (old == start && xyz == end) || (xyz == start && old == end)
            };
            result.full_width |= segment_ends_at(53.0);
            result.shortened |= segment_ends_at(52.18);
        }
        result
    }
}

fn update_position<'a>(words: impl Iterator<Item = &'a str>, xyz: &mut [f64; 3]) -> f64 {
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
