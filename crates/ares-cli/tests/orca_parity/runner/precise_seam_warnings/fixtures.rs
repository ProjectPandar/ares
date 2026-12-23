//! Test-only 3MF edits: start from tracked projects and rewrite only the
//! modifier volume / model settings members.

use std::io::{Cursor, Read, Write};

use regex::Regex;
use serde_json::Value;

const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const CENTER: &[u8] =
    include_bytes!("../../../../../../tests/parity/saved-precise-seam-volumes/center.3mf");

#[derive(Clone, Copy)]
pub(crate) enum WarningKind {
    FullContain,
    NoEffect,
    Multiple,
    WeakBlockedFull,
    TwoReasons,
    SameReasonTwoObjects,
}

struct VolumeSpec {
    model_id: u32,
    seam_type: &'static str,
    bounds: (f64, f64, f64, f64, f64, f64),
    targets: Vec<(u32, &'static str)>,
}

fn read_member(bytes: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut entry = archive.by_name(name).unwrap();
    let mut data = Vec::new();
    entry.read_to_end(&mut data).unwrap();
    data
}

fn modifier_model(
    model_id: u32,
    (x0, x1, y0, y1, z0, z1): (f64, f64, f64, f64, f64, f64),
) -> Vec<u8> {
    let template = String::from_utf8(read_member(CENTER, "3D/Objects/modifier.model")).unwrap();
    let text = template.replace("<object id=\"3\"", &format!("<object id=\"{model_id}\""));
    let vertices = [
        (x0, y0, z0),
        (x1, y0, z0),
        (x0, y1, z0),
        (x1, y1, z0),
        (x0, y0, z1),
        (x1, y0, z1),
        (x0, y1, z1),
        (x1, y1, z1),
    ];
    let pattern = Regex::new(r#"<vertex x="[^"]+" y="[^"]+" z="[^"]+"/>"#).unwrap();
    let mut index = 0;
    let text = pattern.replace_all(&text, |_: &regex::Captures<'_>| {
        let (x, y, z) = vertices[index];
        index += 1;
        format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>")
    });
    text.into_owned().into_bytes()
}

fn replace_object_block(text: &str, object_id: u32, edit: impl Fn(String) -> String) -> String {
    let pattern = Regex::new(&format!(
        r#"(?s)(<object id="{object_id}"[^>]*>.*?</object>)"#
    ))
    .unwrap();
    let capture = pattern.captures(text).unwrap();
    let whole = capture.get(0).unwrap();
    let replacement = edit(whole.as_str().to_owned());
    format!(
        "{}{}{}",
        &text[..whole.start()],
        replacement,
        &text[whole.end()..]
    )
}

fn add_second_plate1_object(model: &str, settings: &str) -> (String, String) {
    let cube_path = {
        let mut archive = zip::ZipArchive::new(Cursor::new(TWO_PLATES)).unwrap();
        (0..archive.len())
            .map(|index| archive.by_index(index).unwrap().name().to_owned())
            .find(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
            .unwrap()
    };
    let object = format!(
        "  <object id=\"4\" p:UUID=\"00000004-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\">\n   <components>\n    <component p:path=\"/{cube_path}\" objectid=\"1\" p:UUID=\"00040000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n   </components>\n  </object>\n"
    );
    let model = model.replace(" </resources>", &format!("{object} </resources>"));
    let item = "  <item objectid=\"4\" p:UUID=\"00000005-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 130 110 5\" printable=\"1\" auto_drop=\"1\"/>\n";
    let model = model.replace(" </build>", &format!("{item} </build>"));
    let object3 = Regex::new(r#"(?s)(<object id="3">.*?</object>)"#)
        .unwrap()
        .captures(settings)
        .unwrap()
        .get(0)
        .unwrap()
        .as_str()
        .to_owned();
    let object4 = object3
        .replace("<object id=\"3\">", "<object id=\"4\">")
        .replace("value=\"cube10.stl\"", "value=\"second-cube\"");
    let settings = settings.replacen("  <plate>", &format!("{object4}\n  <plate>"), 1);
    let instance = "    <model_instance>\n      <metadata key=\"object_id\" value=\"4\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"99\"/>\n    </model_instance>\n";
    let settings = settings.replacen("  </plate>", &format!("{instance}  </plate>"), 1);
    (model, settings)
}

pub(crate) fn warning_project(kind: WarningKind) -> Vec<u8> {
    build_warning_project(kind, false)
}

pub(crate) fn spiral_project(kind: WarningKind) -> Vec<u8> {
    build_warning_project(kind, true)
}

fn build_warning_project(kind: WarningKind, spiral_mode: bool) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(TWO_PLATES)).unwrap();
    let mut members = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        members.push((entry.name().to_owned(), data));
    }
    let mut model = String::from_utf8(read_member(TWO_PLATES, "3D/3dmodel.model")).unwrap();
    let mut rels =
        String::from_utf8(read_member(TWO_PLATES, "3D/_rels/3dmodel.model.rels")).unwrap();
    let mut settings =
        String::from_utf8(read_member(TWO_PLATES, "Metadata/model_settings.config")).unwrap();
    let specs = match kind {
        WarningKind::FullContain => vec![VolumeSpec {
            model_id: 4,
            seam_type: "precise_seam_center",
            bounds: (-10.0, 10.0, -10.0, 10.0, -6.0, 6.0),
            targets: vec![(2, "modifier")],
        }],
        WarningKind::NoEffect => vec![VolumeSpec {
            model_id: 4,
            seam_type: "precise_seam_center",
            bounds: (5.0, 5.01, -2.0, 2.0, -1.0, 1.0),
            targets: vec![(2, "modifier")],
        }],
        WarningKind::Multiple => vec![VolumeSpec {
            model_id: 4,
            seam_type: "precise_seam_center",
            bounds: (-10.0, 10.0, -0.5, 0.5, -1.0, 1.0),
            targets: vec![(2, "modifier")],
        }],
        WarningKind::WeakBlockedFull => vec![VolumeSpec {
            model_id: 4,
            seam_type: "precise_seam_blocked",
            bounds: (-10.0, 10.0, -10.0, 10.0, -6.0, 6.0),
            targets: vec![(2, "modifier")],
        }],
        WarningKind::TwoReasons => vec![
            VolumeSpec {
                model_id: 4,
                seam_type: "precise_seam_center",
                bounds: (-10.0, 10.0, -10.0, 10.0, -6.0, 6.0),
                targets: vec![(2, "modifier")],
            },
            VolumeSpec {
                model_id: 5,
                seam_type: "precise_seam_center",
                bounds: (5.0, 5.01, -2.0, 2.0, -1.0, 1.0),
                targets: vec![(2, "modifier2")],
            },
        ],
        WarningKind::SameReasonTwoObjects => {
            let (next_model, next_settings) = add_second_plate1_object(&model, &settings);
            model = next_model;
            settings = next_settings;
            vec![VolumeSpec {
                model_id: 4,
                seam_type: "precise_seam_center",
                bounds: (5.0, 5.01, -2.0, 2.0, -1.0, 1.0),
                targets: vec![(2, "modifier"), (4, "modifier2")],
            }]
        }
    };
    let mut extra_members = Vec::new();
    for spec in specs {
        let path = format!("3D/Objects/modifier{}.model", spec.model_id);
        extra_members.push((path.clone(), modifier_model(spec.model_id, spec.bounds)));
        rels = rels.replace(
            "</Relationships>",
            &format!(
                "<Relationship Target=\"/{path}\" Id=\"rel-modifier-{}\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>",
                spec.model_id
            ),
        );
        for (object_id, name) in spec.targets {
            model = replace_object_block(&model, object_id, |block| {
                block.replace(
                    "</components>",
                    &format!(
                        "   <component p:path=\"/{path}\" objectid=\"{}\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n   </components>",
                        spec.model_id
                    ),
                )
            });
            settings = replace_object_block(&settings, object_id, |block| {
                block.replace(
                    "\n  </object>",
                    &format!(
                        "\n    <part id=\"{}\" subtype=\"modifier_part\"><metadata key=\"precise_seam_type\" value=\"{}\"/><metadata key=\"name\" value=\"{name}\"/><metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/></part>\n  </object>",
                        spec.model_id, spec.seam_type
                    ),
                )
            });
        }
    }
    let mut output = Cursor::new(Vec::new());
    let options =
        zip::write::SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    {
        let mut writer = zip::ZipWriter::new(&mut output);
        for (name, data) in members.drain(..).chain(extra_members) {
            let data = match name.as_str() {
                "3D/3dmodel.model" => model.as_bytes().to_vec(),
                "3D/_rels/3dmodel.model.rels" => rels.as_bytes().to_vec(),
                "Metadata/model_settings.config" => settings.as_bytes().to_vec(),
                "Metadata/project_settings.config" if spiral_mode => {
                    let mut settings: Value = serde_json::from_slice(&data).unwrap();
                    settings["spiral_mode"] = Value::from("1");
                    serde_json::to_vec(&settings).unwrap()
                }
                _ => data,
            };
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    output.into_inner()
}

pub(crate) fn tracked_control(name: &str) -> Vec<u8> {
    let path = crate::runner::repo_root()
        .join("tests/parity/saved-precise-seam-volumes")
        .join(format!("{name}.3mf"));
    std::fs::read(path).unwrap()
}
