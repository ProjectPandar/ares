#![cfg(target_os = "linux")]
//! Third-party 3MF files that list several instances of one object
//! (`bbs_3mf.cpp:2140-2330`): Native splits them into separate objects before
//! it applies the saved metadata, and keeps published files as they are.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::files::{compare_slice, fixture};
use crate::{
    case_support::{
        cli_run as run,
        export_3mf::{archive_members, compare_archive_members},
        export_3mf_sliced::compare_sliced_archives,
    },
    native_wall_clock::result_comparison_bytes,
};

const E3: &[u8] = include_bytes!("../../../../tests/parity/orca_cli_ender3.3mf");
const MODEL: &str = "3D/3dmodel.model";
const MESH: &str = "3D/Objects/cube10.stl_1.model";
const SETTINGS: &str = "Metadata/model_settings.config";
const PROJECT: &str = "Metadata/project_settings.config";
const RANGES: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<objects><object id="1"><range min_z="2" max_z="6"><option opt_key="layer_height">0.1</option><option opt_key="wall_loops">4</option></range></object></objects>"#;
const HEIGHTS: &str = "object_id=1|0;0.2;0.2;0.2;4;0.1;6;0.1;8;0.28;10;0.28\n";
const EARS: &str = "brim_points_format_version=0\nobject_id=1|-5.0 -5.0 -5.0 5.0\n";
const CUT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<objects><object id="1"><cut_id id="7" check_sum="1" connectors_cnt="1"/><connectors><connector volume_id="0" type="0" r_tolerance="0.1" h_tolerance="0.2"/></connectors></object></objects>"#;

/// The build item that the fixture model lists first.
fn build_item(model: &str) -> String {
    let line = model.lines().find(|line| line.contains("<item ")).unwrap();
    line.to_owned()
}

fn block<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text.find(start).unwrap();
    &text[from..from + text[from..].find(end).unwrap() + end.len()]
}

fn replaced(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "fixture lost {from}");
    text.replace(from, to)
}

/// Drops the BBL metadata, adds a second instance and applies `edit` to every text member.
fn third_party_3mf(edit: impl Fn(&str, String) -> String, extra: &[(&str, &str)]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(E3)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if !matches!(entry.name(), MODEL | MESH | SETTINGS | PROJECT) {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut text = String::new();
        entry.read_to_string(&mut text).unwrap();
        if entry.name() == MODEL {
            text = text
                .lines()
                .filter(|line| {
                    !["OrcaSlicer", "Application", "BambuStudio:3mfVersion"]
                        .iter()
                        .any(|tag| line.contains(&format!("<metadata name=\"{tag}\">")))
                })
                .flat_map(|line| [line, "\n"])
                .collect();
            let item = build_item(&text);
            let second = replaced(&item, " 110 110 5\"", " 130 110 5\"");
            text = text.replace(&item, &format!("{item}\n{second}"));
        }
        output.start_file(entry.name(), options).unwrap();
        output
            .write_all(edit(entry.name(), text).as_bytes())
            .unwrap();
    }
    for (name, text) in extra {
        output.start_file(*name, options).unwrap();
        output.write_all(text.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn edit_member(
    member: &'static str,
    edit: impl Fn(String) -> String,
) -> impl Fn(&str, String) -> String {
    move |name, text| if name == member { edit(text) } else { text }
}

/// Adds saved options to the object, before its extruder.
fn object_options(options: &'static str) -> impl Fn(&str, String) -> String {
    edit_member(SETTINGS, move |text| {
        let extruder = "<metadata key=\"extruder\" value=\"1\"/>";
        replaced(&text, extruder, &format!("{options}{extruder}"))
    })
}

/// Adds a half-size part of the given type inside the cube, with its own options.
fn second_part(subtype: &'static str) -> impl Fn(&str, String) -> String {
    move |name, text| match name {
        MODEL => replaced(
            &text,
            "   </components>",
            "    <component p:path=\"/3D/Objects/cube10.stl_1.model\" objectid=\"5\" transform=\"0.5 0 0 0 0.5 0 0 0 0.5 2 0 0\"/>\n   </components>",
        ),
        MESH => {
            let object = block(&text, "<object id=\"1\"", "</object>").to_owned();
            let second = replaced(&object, "id=\"1\"", "id=\"5\"").replace("00010000", "00050000");
            text.replace(&object, &format!("{object}\n{second}"))
        }
        SETTINGS => {
            let part = block(&text, "<part id=\"1\"", "</part>").to_owned();
            let second = replaced(
                &part,
                "id=\"1\" subtype=\"normal_part\"",
                &format!("id=\"5\" subtype=\"{subtype}\""),
            )
            .replace(
                "<metadata key=\"source_file\"",
                "<metadata key=\"sparse_infill_density\" value=\"60%\"/>\n<metadata key=\"source_file\"",
            );
            text.replace(&part, &format!("{part}\n{second}"))
        }
        _ => text,
    }
}

/// Adds a second object with the same mesh and `count` instances.
fn second_object(text: &str, count: usize) -> String {
    let object = block(text, "<object id=\"2\"", "</object>").to_owned();
    let second = replaced(&object, "id=\"2\"", "id=\"7\" name=\"second\"")
        .replace("00000001-61cb", "00000007-61cb");
    let item = replaced(&build_item(text), "objectid=\"2\"", "objectid=\"7\"");
    let items: String = (0..count)
        .map(|index| {
            let x = 90 + 20 * index;
            replaced(&item, " 110 110 5\"", &format!(" {x} 140 5\"")) + "\n"
        })
        .collect();
    text.replace(&object, &format!("{object}\n{second}"))
        .replace("</build>", &format!("{items}</build>"))
}

fn published(name: &str, text: String) -> String {
    edit_member(MODEL, |text| {
        replaced(
            &text,
            "<resources>",
            "<metadata name=\"orca_published\">1</metadata><resources>",
        )
    })(name, text)
}

fn arguments(options: &[&str], input: &Path) -> Vec<OsString> {
    ["--arrange", "0"]
        .iter()
        .chain(options)
        .map(OsString::from)
        .chain([input.into()])
        .collect()
}

/// Compares the G-code of `--slice 0`, the exported STL files and every member
/// of the project and of the sliced project. Native writes the objects of the model settings in
/// pointer order, so both comparisons accept any order of those records.
fn compare(label: &str, bytes: &[u8]) {
    let Some((runner, root)) = fixture(&format!("third-party-split-{label}-")) else {
        return;
    };
    let input = root.join("model.3mf");
    fs::write(&input, bytes).unwrap();
    for (action, options) in [
        ("slice", ["--slice", "0", "--outputdir", "out"].as_slice()),
        ("stl", &["--export-stl", "--outputdir", "out"]),
        ("export", &["--export-3mf", "x.3mf"]),
        ("sliced-export", &["--slice", "0", "--export-3mf", "x.3mf"]),
    ] {
        let case = root.join(action);
        fs::create_dir_all(&case).unwrap();
        let argv = arguments(options, &input);
        if matches!(action, "slice" | "stl") {
            compare_slice(&runner, &case, argv);
        } else {
            compare_export(runner.bin(), &case, &argv, action);
        }
    }
}

fn compare_export(native_bin: &Path, root: &Path, argv: &[OsString], action: &str) {
    let native = run(native_bin, root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(native.status.code(), Some(0), "Native: {root:?}");
    assert_eq!(ares.status.code(), Some(0), "exit: {root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr: {root:?}");
    let report = |side: &str| {
        fs::read(root.join(side).join("cwd/result.json"))
            .map(|bytes| result_comparison_bytes(&bytes))
            .ok()
    };
    assert_eq!(report("ares"), report("native"), "report: {root:?}");
    eprintln!("comparing the packages at {root:?}");
    let [native, ares] = ["native", "ares"].map(|side| root.join(side).join("cwd/x.3mf"));
    if action == "export" {
        compare_archive_members(&archive_members(&native), &archive_members(&ares), &ares);
    } else {
        compare_sliced_archives(&native, &ares);
    }
}

#[test]
fn third_party_split_instances_match_native() {
    compare("plain", &third_party_3mf(|_, text| text, &[]));
}

#[test]
fn third_party_split_leaves_published_instances() {
    compare("published", &third_party_3mf(published, &[]));
}

#[test]
fn third_party_split_object_settings_match_native() {
    let options = "<metadata key=\"sparse_infill_density\" value=\"40%\"/>\n<metadata key=\"wall_loops\" value=\"5\"/>\n";
    compare(
        "object-settings",
        &third_party_3mf(object_options(options), &[]),
    );
}

#[test]
fn third_party_split_part_settings_match_native() {
    let part_settings = edit_member(SETTINGS, |text| {
        replaced(
            &text,
            "<metadata key=\"source_file\"",
            "<metadata key=\"wall_loops\" value=\"5\"/>\n<metadata key=\"source_file\"",
        )
    });
    compare("part-settings", &third_party_3mf(part_settings, &[]));
}

#[test]
fn third_party_split_source_fields_match_native() {
    let source = edit_member(SETTINGS, |text| {
        let text = replaced(
            &text,
            "key=\"source_file\" value=\"cube10.stl\"",
            "key=\"source_file\" value=\"dir/part.stl\"",
        );
        let text = replaced(
            &text,
            "key=\"source_object_id\" value=\"0\"",
            "key=\"source_object_id\" value=\"3\"",
        );
        replaced(
            &text,
            "key=\"source_offset_x\" value=\"0\"",
            "key=\"source_offset_x\" value=\"2.5\"",
        )
    });
    compare("source", &third_party_3mf(source, &[]));
}

#[test]
fn third_party_split_extruder_matches_native() {
    let extruder = edit_member(SETTINGS, |text| {
        replaced(
            &text,
            "key=\"extruder\" value=\"1\"",
            "key=\"extruder\" value=\"2\"",
        )
    });
    compare("extruder", &third_party_3mf(extruder, &[]));
}

#[test]
fn third_party_split_without_settings_matches_native() {
    let no_settings = edit_member(SETTINGS, |_| {
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n</config>\n".to_owned()
    });
    compare("no-settings", &third_party_3mf(no_settings, &[]));
}

#[test]
fn third_party_split_object_colour_matches_native() {
    let coloured = |name: &str, text: String| match name {
        MODEL => replaced(
            &replaced(
                &text,
                "<resources>",
                "<resources><m:colorgroup id=\"8\"><m:color color=\"#FF0000\"/></m:colorgroup><m:colorgroup id=\"9\"><m:color color=\"#0000FF\"/></m:colorgroup>",
            ),
            "<object id=\"2\"",
            "<object id=\"2\" pid=\"9\"",
        ),
        SETTINGS => "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n</config>\n".to_owned(),
        _ => text,
    };
    compare("colour", &third_party_3mf(coloured, &[]));
}

#[test]
fn third_party_split_painting_matches_native() {
    let painted = edit_member(MESH, |text| {
        replaced(
            &text,
            "<triangle v1=\"0\" v2=\"1\" v3=\"2\"/>",
            "<triangle v1=\"0\" v2=\"1\" v3=\"2\" paint_seam=\"4\" paint_supports=\"4\"/>",
        )
    });
    compare("painted", &third_party_3mf(painted, &[]));
}

#[test]
fn third_party_split_modifier_matches_native() {
    compare(
        "modifier",
        &third_party_3mf(second_part("modifier_part"), &[]),
    );
}

#[test]
fn third_party_split_negative_part_matches_native() {
    compare(
        "negative",
        &third_party_3mf(second_part("negative_part"), &[]),
    );
}

#[test]
fn third_party_split_layer_ranges_match_native() {
    let ranges = [("Metadata/layer_config_ranges.xml", RANGES)];
    compare("ranges", &third_party_3mf(|_, text| text, &ranges));
}

#[test]
fn third_party_split_layer_heights_match_native() {
    let heights = [("Metadata/layer_heights_profile.txt", HEIGHTS)];
    compare("heights", &third_party_3mf(|_, text| text, &heights));
}

#[test]
fn third_party_split_brim_ears_match_native() {
    let painted = edit_member(PROJECT, |text| {
        let mut config: serde_json::Value = serde_json::from_str(&text).unwrap();
        config["brim_type"] = "painted".into();
        config["brim_width"] = "5".into();
        config.to_string()
    });
    let ears = [("Metadata/brim_ear_points.txt", EARS)];
    compare("ears", &third_party_3mf(painted, &ears));
}

#[test]
fn third_party_split_cut_information_matches_native() {
    let cut = [("Metadata/cut_information.xml", CUT)];
    compare("cut", &third_party_3mf(|_, text| text, &cut));
}

#[test]
fn third_party_split_auto_drop_matches_native() {
    let high = |text: &str| replaced(text, " 130 110 5\"", " 130 110 9\"");
    let item = edit_member(MODEL, move |text| {
        replaced(&high(&text), "auto_drop=\"1\"", "auto_drop=\"0\"")
    });
    compare("item-auto-drop", &third_party_3mf(item, &[]));
    let object = move |name: &str, text: String| match name {
        MODEL => high(&text),
        SETTINGS => replaced(
            &text,
            "<object id=\"2\">",
            "<object id=\"2\" auto_drop=\"0\">",
        ),
        _ => text,
    };
    compare("object-auto-drop", &third_party_3mf(object, &[]));
}

#[test]
fn third_party_split_several_objects_match_native() {
    let two_and_three = edit_member(MODEL, |text| second_object(&text, 3));
    compare("two-and-three", &third_party_3mf(two_and_three, &[]));
}
