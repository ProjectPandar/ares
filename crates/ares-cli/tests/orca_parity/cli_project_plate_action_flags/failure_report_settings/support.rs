use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Map, Value, json};

use crate::runner::repo_root;

const ROOT: &str = "3D/3dmodel.model";
const SETTINGS: &str = "Metadata/project_settings.config";
const MODEL: &str = "Metadata/model_settings.config";
const OVERVIEW: &str = "custom-gcode-overview/overview.3mf";
const TWO_PLATES: &str = "custom-gcode-overview/two-plates.3mf";
const PHYSICAL: &str = "spiral-lift-printable-area/physical-2.3mf";
const MIXED: &str = "mixed-filament-runtime/fixed-whole.3mf";
const AUTO: &str = "h2c-auto-flush-hybrid/right-3-3.3mf";
const H2C: &str = "bbl-type1-tower/h2c-0.8-same-head.3mf";
const SINGLE: &[&str] = &["0", "1"];
const SECOND: &[&str] = &["0", "2"];

pub(super) struct Case {
    pub(super) label: &'static str,
    pub(super) code: i32,
    pub(super) project: Vec<u8>,
    pub(super) flags: &'static [&'static str],
    pub(super) selections: &'static [&'static str],
}

fn fixture(path: &str) -> Vec<u8> {
    fs::read(repo_root().join("tests/parity").join(path)).unwrap()
}

fn replace_once(text: &str, old: &str, new: &str) -> String {
    assert_eq!(text.matches(old).count(), 1, "missing {old:?}");
    text.replacen(old, new, 1)
}

fn patched(input: &[u8], mut edit: impl FnMut(&str, &str) -> Option<String>) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let replacement = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| edit(&name, text))
            .map(String::into_bytes);
        output
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(replacement.as_deref().unwrap_or(&bytes))
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn patch_settings(input: &[u8], edit: impl FnOnce(&mut Map<String, Value>)) -> Vec<u8> {
    let mut edit = Some(edit);
    patched(input, |name, text| {
        if name != SETTINGS {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        edit.take().unwrap()(settings.as_object_mut().unwrap());
        Some(settings.to_string())
    })
}

fn mixed_mismatch() -> Vec<u8> {
    patch_settings(&fixture(MIXED), |settings| {
        settings.insert("enable_mixed_color_sublayer".into(), json!("1"));
        settings.insert("filament_type".into(), json!(["PLA", "PETG", "PLA"]));
    })
}

fn mixed_two_plates() -> Vec<u8> {
    let item = r#"  <item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 128 134 5" printable="1" auto_drop="1"/>"#;
    let second = r#"  <item objectid="4" p:UUID="00000004-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 384 134 5" printable="1" auto_drop="1"/>"#;
    let plate = "  <plate>\n    <metadata key=\"plater_id\" value=\"2\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>\n    <metadata key=\"gcode_file\" value=\"\"/>\n    <model_instance>\n      <metadata key=\"object_id\" value=\"4\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"46\"/>\n    </model_instance>\n  </plate>\n";
    patched(&mixed_mismatch(), |name, text| match name {
        ROOT => Some(replace_once(text, item, &format!("{item}\n{second}"))),
        MODEL => {
            let mut settings = replace_once(
                text,
                "    <metadata key=\"extruder\" value=\"3\"/>",
                "    <metadata key=\"extruder\" value=\"1\"/>",
            );
            let start = settings.find("  <object id=\"2\">").unwrap();
            let close = "</object>";
            let end = settings[start..].find(close).unwrap() + start + close.len();
            let object = &settings[start..end];
            let copied = object
                .replacen("id=\"2\"", "id=\"4\"", 1)
                .replace("cube0.stl", "cube1.stl")
                .replacen(
                    "key=\"extruder\" value=\"1\"",
                    "key=\"extruder\" value=\"3\"",
                    1,
                )
                .replacen("id=\"1\"", "id=\"3\"", 1);
            let insert = settings.find("  <plate>").unwrap();
            settings.insert_str(insert, &format!("{copied}\n"));
            let insert = settings
                .find("  </plate>")
                .map(|end| end + "  </plate>\n".len())
                .unwrap();
            settings.insert_str(insert, plate);
            Some(settings)
        }
        _ => None,
    })
}

fn two_plates_with_extra_cube() -> Vec<u8> {
    let item = r#"  <item objectid="3" p:UUID="00000004-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 374 110 5" printable="1" auto_drop="1"/>"#;
    let extra_item = item
        .replacen("00000004-", "00000005-", 1)
        .replace("374 110 5", "404 110 5");
    let instance = r#"    <model_instance>
      <metadata key="object_id" value="3"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="15"/>
    </model_instance>"#;
    let extra_instance = instance
        .replace("instance_id\" value=\"0\"", "instance_id\" value=\"1\"")
        .replace("identify_id\" value=\"15\"", "identify_id\" value=\"16\"");
    patched(&fixture(TWO_PLATES), |name, text| match name {
        ROOT => Some(replace_once(text, item, &format!("{item}\n{extra_item}"))),
        MODEL => Some(replace_once(
            text,
            instance,
            &format!("{instance}\n{extra_instance}"),
        )),
        _ => None,
    })
}

fn with_meta(block: &str, extra: &[(&str, &str)]) -> String {
    let mut result = block.to_owned();
    for (key, value) in extra {
        let prefix = format!("<metadata key=\"{key}\" value=\"");
        if let Some(start) = result.find(&prefix) {
            let value_start = start + prefix.len();
            let value_end = result[value_start..].find('"').unwrap() + value_start;
            result.replace_range(value_start..value_end, value);
        } else {
            let close = result.rfind("  </plate>").unwrap();
            result.insert_str(
                close,
                &format!("    <metadata key=\"{key}\" value=\"{value}\"/>\n"),
            );
        }
    }
    result
}

fn physical_two_plates(
    second_x: &str,
    plate1_meta: &[(&str, &str)],
    plate2_meta: &[(&str, &str)],
) -> Vec<u8> {
    let item = r#"  <item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 138.25 128 5" printable="1" auto_drop="1"/>"#;
    let second = format!(
        r#"  <item objectid="3" p:UUID="00000005-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 {second_x} 128 5" printable="1" auto_drop="1"/>"#
    );
    patched(&fixture(PHYSICAL), |name, text| match name {
        ROOT => {
            let start = text.find("  <object id=\"2\"").unwrap();
            let close = "</object>";
            let end = text[start..].find(close).unwrap() + start + close.len();
            let copied = text[start..end]
                .replacen("id=\"2\"", "id=\"3\"", 1)
                .replacen("00000001-", "00000003-", 1)
                .replacen("00010000-", "00030000-", 1);
            let resources = text.find(" </resources>").unwrap();
            let expanded = format!("{}{copied}\n{}", &text[..resources], &text[resources..]);
            Some(replace_once(&expanded, item, &format!("{item}\n{second}")))
        }
        MODEL => {
            let object_start = text.find("  <object id=\"2\">").unwrap();
            let object_close = "</object>";
            let object_end = text[object_start..].find(object_close).unwrap()
                + object_start
                + object_close.len();
            let copied = text[object_start..object_end].replacen("id=\"2\"", "id=\"3\"", 1);
            let start = text.find("  <plate>").unwrap();
            let close = "  </plate>";
            let end = text[start..].find(close).unwrap() + start + close.len();
            let plate = &text[start..end];
            let first = with_meta(plate, plate1_meta);
            let second = plate
                .replacen(
                    "<metadata key=\"plater_id\" value=\"1\"/>",
                    "<metadata key=\"plater_id\" value=\"2\"/>",
                    1,
                )
                .replacen(
                    "<metadata key=\"object_id\" value=\"2\"/>",
                    "<metadata key=\"object_id\" value=\"3\"/>",
                    1,
                )
                .replacen(
                    "<metadata key=\"identify_id\" value=\"14\"/>",
                    "<metadata key=\"identify_id\" value=\"15\"/>",
                    1,
                );
            let second = with_meta(&second, plate2_meta);
            Some(format!(
                "{}{copied}\n{first}\n{second}{}",
                &text[..start],
                &text[end..]
            ))
        }
        _ => None,
    })
}

pub(super) fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    let overview_off_bed = patched(&fixture(OVERVIEW), |name, text| {
        (name == ROOT).then(|| {
            replace_once(
                text,
                "transform=\"1 0 0 0 1 0 0 0 1 110 110 5\"",
                "transform=\"1 0 0 0 1 0 0 0 1 1000 110 5\"",
            )
        })
    });
    let two_off_bed = patched(&fixture(TWO_PLATES), |name, text| {
        (name == ROOT).then(|| {
            replace_once(
                text,
                "transform=\"1 0 0 0 1 0 0 0 1 374 110 5\"",
                "transform=\"1 0 0 0 1 0 0 0 1 1000 110 5\"",
            )
        })
    });
    let unsupported = patch_settings(
        &physical_two_plates(
            "467.2",
            &[("filament_maps", "1")],
            &[("filament_maps", "2")],
        ),
        |settings| {
            settings.insert("filament_printable".into(), json!(["1"]));
        },
    );
    cases.extend([
        Case {
            label: "empty-single",
            code: -50,
            project: overview_off_bed,
            flags: &[],
            selections: SINGLE,
        },
        Case {
            label: "empty-second",
            code: -50,
            project: two_off_bed,
            flags: &[],
            selections: SECOND,
        },
        Case {
            label: "partly-single",
            code: -52,
            project: fixture("partial-volume/nonprintable-crossing.3mf"),
            flags: &[],
            selections: SINGLE,
        },
        Case {
            label: "partly-second",
            code: -52,
            project: fixture("partial-volume/second-plate.3mf"),
            flags: &[],
            selections: SECOND,
        },
        Case {
            label: "triangles-single",
            code: -59,
            project: fixture(OVERVIEW),
            flags: &["--mtcpp", "11"],
            selections: SINGLE,
        },
        Case {
            label: "triangles-second",
            code: -59,
            project: two_plates_with_extra_cube(),
            flags: &["--mtcpp", "13"],
            selections: SECOND,
        },
        Case {
            label: "skip-single",
            code: -60,
            project: fixture(OVERVIEW),
            flags: &["--skip-objects", "14"],
            selections: SINGLE,
        },
        Case {
            label: "skip-second",
            code: -60,
            project: fixture(TWO_PLATES),
            flags: &["--skip-objects", "15"],
            selections: SECOND,
        },
        Case {
            label: "mixed-single",
            code: -69,
            project: mixed_mismatch(),
            flags: &[],
            selections: SINGLE,
        },
        Case {
            label: "mixed-second",
            code: -69,
            project: mixed_two_plates(),
            flags: &[],
            selections: SECOND,
        },
        Case {
            label: "mapping-single",
            code: -66,
            project: fixture(PHYSICAL),
            flags: &["--scale", "1.1", "--rotate", "15"],
            selections: SINGLE,
        },
        Case {
            label: "mapping-second",
            code: -66,
            project: physical_two_plates("317.2", &[], &[]),
            flags: &[],
            selections: SECOND,
        },
        Case {
            label: "extruder-single",
            code: -68,
            project: fixture(AUTO),
            flags: &[
                "--filament-map-mode",
                "Manual",
                "--filament-printable",
                "1",
                "--filament-map",
                "2",
            ],
            selections: SINGLE,
        },
        Case {
            label: "extruder-second",
            code: -68,
            project: unsupported,
            flags: &[],
            selections: SECOND,
        },
        Case {
            label: "nozzle-single",
            code: -2,
            project: fixture(H2C),
            flags: &["--extruder-max-nozzle-count", "1,1"],
            selections: SINGLE,
        },
        Case {
            label: "nozzle-second",
            code: -2,
            project: physical_two_plates(
                "467.2",
                &[("filament_map_mode", "Manual")],
                &[("filament_map_mode", "Nozzle Manual")],
            ),
            flags: &["--extruder-max-nozzle-count", "1,1"],
            selections: SECOND,
        },
    ]);
    cases
}
