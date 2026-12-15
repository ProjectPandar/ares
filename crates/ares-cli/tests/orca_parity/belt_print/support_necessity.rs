//! PrintObject.cpp:962–986 and Support/TreeSupport.cpp:929–1046.

use std::{fs, path::Path};

use serde_json::Value;

use super::rewrite_project;
use crate::{
    OrcaRunner, artifacts,
    case_support::{cli_inventory, invoke_cli},
    golden,
};

const ONE_SLOT: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-multipart-three-parts-one-slot.3mf"
);
const SECOND_SLOT: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-multipart-three-parts-two-slots-slot2.3mf"
);
const SETTINGS: &str = "Metadata/model_settings.config";
const MODEL: &str = "3D/3dmodel.model";

#[derive(Clone, Copy, Debug)]
enum Shape {
    TwoParts,
    Raised,
    ThreeParts,
    CutPart,
    TwoCutters,
    Copies,
}

#[test]
fn two_parts_touching_belt() {
    compare(ONE_SLOT, Shape::TwoParts, None);
}

#[test]
fn strict_accepts_both_parts_touching_belt() {
    compare(ONE_SLOT, Shape::TwoParts, Some("--strict"));
}

#[test]
fn no_check_accepts_both_parts_touching_belt() {
    compare(ONE_SLOT, Shape::TwoParts, Some("--no-check"));
}

#[test]
fn raised_part_needs_support() {
    compare(ONE_SLOT, Shape::Raised, None);
}

#[test]
fn strict_rejects_raised_part() {
    compare(ONE_SLOT, Shape::Raised, Some("--strict"));
}

#[test]
fn three_parts_touching_belt() {
    compare(ONE_SLOT, Shape::ThreeParts, None);
}

#[test]
fn cut_part_touching_belt() {
    compare(ONE_SLOT, Shape::CutPart, None);
}

#[test]
fn part_with_two_cutters_touching_belt() {
    compare(ONE_SLOT, Shape::TwoCutters, None);
}

#[test]
fn both_copies_touching_belt() {
    compare(ONE_SLOT, Shape::Copies, None);
}

#[test]
fn two_parts_touching_belt_using_second_slot() {
    compare(SECOND_SLOT, Shape::TwoParts, None);
}

#[test]
fn three_parts_touching_belt_using_second_slot() {
    compare(SECOND_SLOT, Shape::ThreeParts, None);
}

#[test]
fn cut_part_touching_belt_using_second_slot() {
    compare(SECOND_SLOT, Shape::CutPart, None);
}

#[test]
fn part_with_two_cutters_touching_belt_using_second_slot() {
    compare(SECOND_SLOT, Shape::TwoCutters, None);
}

#[test]
fn both_copies_touching_belt_using_second_slot() {
    compare(SECOND_SLOT, Shape::Copies, None);
}

fn compare(source: &[u8], shape: Shape, option: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt support checks require Native OrcaSlicer");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("belt-support-check-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let saved = resave(&runner, &root, source);
    let input = root.join("input.3mf");
    fs::write(&input, project(&saved, shape)).unwrap();
    let mut args = Vec::from_iter(option);
    args.extend([
        "--slice",
        "1",
        "--outputdir",
        "out",
        input.to_str().unwrap(),
    ]);
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    let reference = root.join("native/cwd");
    let actual = root.join("ares/cwd");
    let expected = report(&reference);
    let raised = matches!(shape, Shape::Raised);
    let rejected = raised && option == Some("--strict");
    assert_eq!(native == Some(0), !rejected, "{root:?}");
    assert_eq!(
        expected["return_code"],
        if rejected { -100 } else { 0 },
        "{root:?}"
    );
    assert_eq!(
        expected["warnings"].as_array().unwrap().len(),
        usize::from(raised),
        "{root:?}"
    );
    let warning = expected["sliced_plates"][0]["warning_message"]
        .as_str()
        .unwrap();
    if raised {
        assert!(warning.contains("floating regions"), "{root:?}");
    } else {
        assert!(warning.is_empty(), "{root:?}");
    }
    assert_eq!(ares, native, "{root:?}");
    assert_eq!(
        cli_inventory(&actual),
        cli_inventory(&reference),
        "{root:?}"
    );
    if !rejected {
        let gcode = |cwd: &Path| fs::read(cwd.join("out/plate_1.gcode")).unwrap();
        golden::compare_ordered_bytes_generator_only(&gcode(&reference), &gcode(&actual))
            .unwrap_or_else(|error| panic!("{error} in {root:?}"));
    }
    assert_eq!(report(&actual), expected, "{root:?}");
}

fn run(bin: &Path, root: &Path, label: &str, args: &[&str]) -> Option<i32> {
    let cwd = root.join(label).join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    invoke_cli(bin, &cwd, args)
}

fn report(cwd: &Path) -> Value {
    let mut result: Value =
        serde_json::from_slice(&fs::read(cwd.join("out/result.json")).unwrap()).unwrap();
    for key in ["prepare_time", "export_time"] {
        result.as_object_mut().unwrap().remove(key);
    }
    for plate in result["sliced_plates"].as_array_mut().unwrap() {
        for key in ["sliced_time", "sliced_time_with_cache"] {
            plate.as_object_mut().unwrap().remove(key);
        }
    }
    result
}

fn resave(runner: &OrcaRunner, root: &Path, source: &[u8]) -> Vec<u8> {
    let input = root.join("parts.3mf");
    let saved = root.join("saved.3mf");
    let parts = rewrite_project(source, |name, bytes| {
        if name != SETTINGS {
            return bytes;
        }
        String::from_utf8(bytes)
            .unwrap()
            .replace(
                r#"<part id="3" subtype="normal_part">"#,
                r#"<part id="3" subtype="negative_part">"#,
            )
            .into_bytes()
    });
    fs::write(&input, parts).unwrap();
    let args = [
        "--export-3mf",
        saved.to_str().unwrap(),
        input.to_str().unwrap(),
    ];
    assert_eq!(
        run(runner.bin(), root, "resave", &args),
        Some(0),
        "{root:?}"
    );
    fs::read(saved).unwrap()
}

// Native numbers the saved parts 1 (model), 2 (cutter), 3 (separate model).
fn project(saved: &[u8], shape: Shape) -> Vec<u8> {
    rewrite_project(saved, |name, bytes| {
        if !matches!(name, MODEL | SETTINGS | "3D/Objects/cube10.stl_1.model") {
            return bytes;
        }
        let mut xml = String::from_utf8(bytes).unwrap();
        match shape {
            Shape::ThreeParts if name == SETTINGS => {
                xml = xml.replace("negative_part", "normal_part");
            }
            Shape::TwoCutters if name == SETTINGS => {
                xml = xml.replace(
                    r#"id="3" subtype="normal_part""#,
                    r#"id="3" subtype="negative_part""#,
                );
            }
            Shape::TwoParts | Shape::Raised | Shape::CutPart => {
                let remove = if matches!(shape, Shape::CutPart) {
                    3
                } else {
                    2
                };
                remove_part(&mut xml, name, remove);
                if matches!(shape, Shape::Raised) && name == MODEL {
                    xml = xml.replace(r#"-7 11 1""#, r#"-7 11 7""#);
                }
            }
            Shape::Copies if name == MODEL => {
                let start = xml.find("  <item ").unwrap();
                let end = start + xml[start..].find("/>").unwrap() + 2;
                let copy = xml[start..end]
                    .replace("00000004-b1ec", "00000005-b1ec")
                    .replace("155 100 0", "195 100 0");
                xml.insert_str(end, &format!("\n{copy}"));
            }
            Shape::Copies if name == SETTINGS => {
                let start = xml.find("    <model_instance>").unwrap();
                let end = start
                    + xml[start..].find("</model_instance>").unwrap()
                    + "</model_instance>".len();
                let copy = xml[start..end]
                    .replace(r#"instance_id" value="0""#, r#"instance_id" value="1""#)
                    .replace(r#"identify_id" value="14""#, r#"identify_id" value="15""#);
                xml.insert_str(end, &format!("\n{copy}"));
            }
            _ => {}
        }
        xml.into_bytes()
    })
}

fn remove_part(xml: &mut String, name: &str, id: u32) {
    let (start, close) = match name {
        SETTINGS => (
            xml.find(&format!(r#"    <part id="{id}""#)).unwrap(),
            "</part>\n",
        ),
        MODEL => {
            let at = xml.find(&format!(r#"objectid="{id}""#)).unwrap();
            (xml[..at].rfind("    <component ").unwrap(), "/>\n")
        }
        _ => (
            xml.find(&format!(r#"  <object id="{id}""#)).unwrap(),
            "</object>\n",
        ),
    };
    let end = start + xml[start..].find(close).unwrap() + close.len();
    xml.replace_range(start..end, "");
}
