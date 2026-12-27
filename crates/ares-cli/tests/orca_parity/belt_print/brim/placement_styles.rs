use super::super::{compare_project_with_native, multi_filament, rewrite_project};
use super::{Cursor, SimpleFileOptions, Value, Write, ZipWriter, json, two_holes_belt_inner};

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const ALONG: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/along.3mf");
const SETTINGS: &str = "Metadata/project_settings.config";

fn solid(base: &[u8], style: &str, extension: &str) -> Vec<u8> {
    let input = rewrite_project(base, |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        config["brim_type"] = json!(style);
        config["brim_width"] = json!("4");
        config["leading_brim_length"] = json!(extension);
        serde_json::to_vec(&config).unwrap()
    });
    if style != "painted" {
        return input;
    }
    let mut writer = ZipWriter::new_append(Cursor::new(input)).unwrap();
    writer
        .start_file("Metadata/brim_ear_points.txt", SimpleFileOptions::default())
        .unwrap();
    writer
        .write_all(b"brim_points_format_version=0\nobject_id=1|0 0 0 5\n")
        .unwrap();
    writer.finish().unwrap().into_inner()
}

fn holes(style: &str) -> Vec<u8> {
    rewrite_project(&two_holes_belt_inner(), |name, bytes| match name {
        SETTINGS => {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            config["brim_type"] = json!(style);
            serde_json::to_vec(&config).unwrap()
        }
        "3D/3dmodel.model" => {
            let xml = String::from_utf8(bytes).unwrap();
            let item = xml.lines().find(|line| line.contains("<item ")).unwrap();
            assert!(item.contains("110 110 0.5"));
            let first = item.replace("110 110 0.5", "60 110 0.5");
            let second = item
                .replace("110 110 0.5", "155 110 0.5")
                .replace("00000002-b1ec", "00000012-b1ec");
            xml.replace(item, &format!("{first}\n{second}"))
                .into_bytes()
        }
        "Metadata/model_settings.config" => {
            let xml = String::from_utf8(bytes).unwrap();
            let (before, rest) = xml.split_once("<model_instance>").unwrap();
            let (entry, after) = rest.split_once("</model_instance>").unwrap();
            let second = entry
                .replace("instance_id\" value=\"0\"", "instance_id\" value=\"1\"")
                .replace("identify_id\" value=\"14\"", "identify_id\" value=\"31\"");
            assert_ne!(entry, second);
            format!("{before}<model_instance>{entry}</model_instance>\n<model_instance>{second}</model_instance>{after}").into_bytes()
        }
        _ => bytes,
    })
}

fn check_brim(gcode: &str, axis: char, split: f64, expected: [usize; 2]) {
    let mut brim = false;
    let mut moves = [0, 0];
    for line in gcode.lines() {
        if let Some(role) = line.strip_prefix(";TYPE:") {
            brim = role == "Brim";
        }
        if !brim || !line.starts_with("G1 ") {
            continue;
        }
        let word = |axis| {
            line.split_ascii_whitespace()
                .find_map(|word| word.strip_prefix(axis)?.parse::<f64>().ok())
        };
        if word('E').is_some_and(|e| e > 0.0)
            && let Some(coordinate) = word(axis)
        {
            moves[usize::from(coordinate > split)] += 1;
        }
    }
    assert_eq!(moves, expected, "Native positive-E brim moves per copy");
}

fn compare_across(name: &str, input: Vec<u8>, expected: [usize; 2]) {
    compare_project_with_native(name, input, |gcode| check_brim(gcode, 'X', 110.0, expected));
}

#[test]
fn auto_brim_on_both_copies() {
    compare_across(
        "placement-auto-brim",
        solid(ACROSS, "auto_brim", "0"),
        [89; 2],
    );
}

#[test]
fn mouse_ear_falls_back_to_outer_on_both_copies() {
    compare_across(
        "placement-mouse-ear",
        solid(ACROSS, "brim_ears", "0"),
        [89; 2],
    );
}

#[test]
fn painted_point_falls_back_to_outer_on_both_copies() {
    compare_across("placement-painted", solid(ACROSS, "painted", "0"), [89; 2]);
}

#[test]
fn leading_edge_extension_across_the_belt() {
    compare_across(
        "placement-leading-extended",
        solid(ACROSS, "leading_edge_only", "4"),
        [29; 2],
    );
}

#[test]
fn leading_edges_on_staggered_layers() {
    compare_project_with_native(
        "placement-leading-along",
        solid(ALONG, "leading_edge_only", "0"),
        |gcode| check_brim(gcode, 'Z', 100.0, [15; 2]),
    );
}

#[test]
fn inner_brim_prints_in_holes_on_both_copies() {
    compare_across("placement-inner-holes", holes("inner_only"), [24; 2]);
}

#[test]
fn inner_and_outer_print_more_than_outer_on_both_copies() {
    // The matching outer-only control prints 77 moves per copy.
    compare_across("placement-both-holes", holes("outer_and_inner"), [101; 2]);
}

#[test]
fn outer_brim_around_holey_copies() {
    compare_across("placement-outer-holes", holes("outer_only"), [77; 2]);
}

#[test]
fn solid_copies_do_not_print_inner_brim() {
    compare_across(
        "placement-inner-solid",
        solid(ACROSS, "inner_only", "0"),
        [0; 2],
    );
}

#[test]
fn no_brim_on_holey_copies() {
    compare_across("placement-no-brim-holes", holes("no_brim"), [0; 2]);
}

#[test]
fn additional_styles_match_native_with_enforced_support() {
    let auto = rewrite_project(&solid(ACROSS, "auto_brim", "0"), |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        config["enable_support"] = json!("0");
        config["enforce_support_layers"] = json!("2");
        serde_json::to_vec(&config).unwrap()
    });
    let inner = rewrite_project(&holes("inner_only"), |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        config["enable_support"] = json!("0");
        config["enforce_support_layers"] = json!("1");
        serde_json::to_vec(&config).unwrap()
    });
    let both = rewrite_project(&holes("outer_and_inner"), |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        config["enable_support"] = json!("0");
        config["enforce_support_layers"] = json!("1");
        serde_json::to_vec(&config).unwrap()
    });
    let leading = rewrite_project(&solid(ACROSS, "leading_edge_only", "4"), |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        config["enable_support"] = json!("0");
        config["enforce_support_layers"] = json!("1");
        serde_json::to_vec(&config).unwrap()
    });
    for (name, input) in [
        ("placement-auto-brim-enforced", auto),
        ("placement-inner-enforced", inner),
        ("placement-both-enforced", both),
        ("placement-leading-enforced", leading),
    ] {
        compare_project_with_native(name, input, |_| {});
    }
}

#[test]
fn auto_brim_with_an_idle_second_slot_on_both_copies() {
    let input = rewrite_project(&solid(ACROSS, "auto_brim", "0"), |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        let mut config = serde_json::from_slice(&bytes).unwrap();
        multi_filament::configure_filaments(&mut config, 2);
        serde_json::to_vec(&config).unwrap()
    });
    compare_across("placement-auto-brim-idle-slot", input, [89; 2]);
}
