use super::{Axis, extract_extrusions, fixture_on};
use crate::object_emission_cases::belt_print;

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const OUTER_BRIM: &[(&str, &str)] = &[("brim_type", "outer_only"), ("brim_width", "4")];

#[test]
fn grid_support_clips_outer_brim_on_belt_copies() {
    let input = fixture_on(ACROSS, Axis::X, "0", OUTER_BRIM);
    belt_print::compare_project_with_native("belt-grid-support-with-outer-brim", input, |gcode| {
        let support = extract_extrusions(gcode);
        assert!(!support.base.is_empty() && !support.interface.is_empty());
        let brim = Brim::observe(gcode);
        assert!(brim.shortened, "Native clips a brim segment beside support");
        assert!(
            !brim.full_width,
            "Native must not print the unclipped segment"
        );
    });
}

#[test]
fn prints_grid_support_without_outer_brim() {
    let input = fixture_on(ACROSS, Axis::X, "0", &[]);
    belt_print::compare_project_with_native("belt-grid-support-without-brim", input, |gcode| {
        let support = extract_extrusions(gcode);
        assert!(!support.base.is_empty() && !support.interface.is_empty());
        assert!(!Brim::observe(gcode).has_motion);
    });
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
            let support = extract_extrusions(gcode);
            assert!(support.base.is_empty() && support.interface.is_empty());
            let brim = Brim::observe(gcode);
            assert!(
                brim.full_width,
                "Native prints the segment with no support obstacle"
            );
            assert!(!brim.shortened);
        },
    );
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
                "M82" | "M83" => relative_e = command == "M83",
                "G0" | "G1" | "G92" => {
                    let old = xyz;
                    let mut extrusion = 0.0;
                    for word in words {
                        let (axis, value) = word.split_at(1);
                        if let Ok(value) = value.parse::<f64>() {
                            match axis {
                                "X" => xyz[0] = value,
                                "Y" => xyz[1] = value,
                                "Z" => xyz[2] = value,
                                "E" => extrusion = value,
                                _ => (),
                            }
                        }
                    }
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
                _ => (),
            }
        }
        result
    }
}
