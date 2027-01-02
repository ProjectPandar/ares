//! Slice B review rules from 2.5.5: filament defaults, object extruder, volume sort, changed_object
//! grounding, delete_volume rules and painting retained across a mesh replacement.

use ares_core::plater::{FilamentSlotEdit, FilamentTarget, PaintTool, TextVolumeSettings};
use ares_core::{
    ConfigOverrides, CutPlug, CutPlugShape, CutPlugStyle, DeleteVolumeOutcome, PaintChannel,
    PlaterSession, Point3d, ProjectVolumeType, Transform3d,
};

use super::super::plater_archive::{read_entry, rewrite_archive};
use super::assert_oracle_like_native;
use crate::runner::repo_root;

const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
const FONT_PATH: &str = "HarmonyOS_Sans_SC_Regular.ttf";

fn font_bytes() -> Vec<u8> {
    std::fs::read(
        repo_root()
            .join("OrcaSlicer/resources/fonts")
            .join(FONT_PATH),
    )
    .unwrap()
}

fn settings(text: &str) -> TextVolumeSettings {
    TextVolumeSettings::file_font(text, FONT_PATH, 6.0)
}

fn read(path: &str) -> Vec<u8> {
    std::fs::read(repo_root().join(path)).unwrap()
}

fn two_filament_prism() -> Vec<u8> {
    rewrite_archive(&read(PRISM), |name, text| {
        (name == "Metadata/project_settings.config").then(|| {
            let mut settings: serde_json::Value = serde_json::from_str(text).unwrap();
            settings["single_extruder_multi_material"] = "1".into();
            settings.to_string()
        })
    })
}

fn session_with_font(input: Vec<u8>) -> PlaterSession {
    let mut session = PlaterSession::load(input).unwrap();
    session
        .register_text_font(FONT_PATH, &font_bytes())
        .unwrap();
    session
}

fn object_block(xml: &str, name: &str) -> String {
    let marker = format!(r#"<metadata key="name" value="{name}"/>"#);
    let index = xml
        .match_indices(&marker)
        .map(|(index, _)| index)
        .find(|&index| {
            xml[..index].rfind("<object ").unwrap_or(0) > xml[..index].rfind("<part ").unwrap_or(0)
        })
        .unwrap();
    let start = xml[..index].rfind("<object ").unwrap();
    let end = index + xml[index..].find("</object>").unwrap() + "</object>".len();
    xml[start..end].to_owned()
}

fn part_block(xml: &str, name: &str) -> String {
    let marker = format!(r#"<metadata key="name" value="{name}"/>"#);
    let index = xml
        .match_indices(&marker)
        .map(|(index, _)| index)
        .find(|&index| {
            xml[..index].rfind("<part ").unwrap_or(0) > xml[..index].rfind("<object ").unwrap_or(0)
        })
        .unwrap();
    let start = xml[..index].rfind("<part ").unwrap();
    let end = index + xml[index..].find("</part>").unwrap() + "</part>".len();
    xml[start..end].to_owned()
}

fn triangle_attributes(xml: &str) -> Vec<Option<String>> {
    let start = xml.find("<triangles>").unwrap() + "<triangles>".len();
    let end = start + xml[start..].find("</triangles>").unwrap();
    xml[start..end]
        .split("<triangle ")
        .skip(1)
        .map(|chunk| {
            let chunk = chunk.split("/>").next().unwrap();
            chunk.find("paint_color=\"").map(|index| {
                let rest = &chunk[index + "paint_color=\"".len()..];
                rest[..rest.find('"').unwrap()].to_owned()
            })
        })
        .collect()
}

#[test]
fn emboss_text_volume_filament_follows_object_and_new_object_has_one() {
    for volume_type in [
        ProjectVolumeType::ModelPart,
        ProjectVolumeType::NegativeVolume,
        ProjectVolumeType::ParameterModifier,
    ] {
        let mut session = session_with_font(two_filament_prism());
        session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
        let object_id = session.project().objects()[0].id();
        session
            .set_filament(
                &[FilamentTarget {
                    object: object_id,
                    volume: None,
                }],
                (2, 2),
            )
            .unwrap();
        let volume = session
            .add_text_volume(0, volume_type, &settings("F"), Some(Transform3d::IDENTITY))
            .unwrap();
        assert_eq!(
            session.project().objects()[0].volumes()[volume].filament(),
            Some(0),
            "{volume_type:?}"
        );
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        let xml = read_entry(&saved, "Metadata/model_settings.config");
        let part = part_block(&xml, "F");
        assert!(
            part.contains(r#"<metadata key="extruder" value="0"/>"#),
            "{volume_type:?}: {part}"
        );
        assert_oracle_like_native(
            &format!("emboss-text-filament-{volume_type:?}"),
            &mut session,
            saved,
            1,
        );
    }

    let mut session = session_with_font(read(PRISM));
    session
        .translate_instance(0, 0, [-60.0, -60.0, 0.0])
        .unwrap();
    session.add_text_object(&settings("F"), None).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let xml = read_entry(&saved, "Metadata/model_settings.config");
    assert!(
        object_block(&xml, "F").contains(r#"<metadata key="extruder" value="1"/>"#),
        "{xml}"
    );
    assert!(
        part_block(&xml, "F").contains(r#"<metadata key="extruder" value="1"/>"#),
        "{xml}"
    );
    assert_oracle_like_native("emboss-text-filament-object", &mut session, saved, 1);
}

#[test]
fn emboss_text_delete_volume_moves_remaining_settings_and_refuses_last_part_and_cut() {
    let input = rewrite_archive(&two_filament_prism(), |name, text| {
        (name == "Metadata/model_settings.config").then(|| {
            let part = text.find(r#"<part id="1""#).unwrap();
            let mesh = part + text[part..].find("<mesh_stat").unwrap();
            let mut xml = text.to_owned();
            xml.insert_str(mesh, "      <metadata key=\"wall_loops\" value=\"3\"/>\n");
            xml
        })
    });
    let mut session = session_with_font(input);
    session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    let object_id = session.project().objects()[0].id();
    let volume_id = session.project().objects()[0].volumes()[0].id();
    session
        .set_filament(
            &[FilamentTarget {
                object: object_id,
                volume: None,
            }],
            (2, 2),
        )
        .unwrap();
    session
        .set_filament_cell(
            FilamentTarget {
                object: object_id,
                volume: Some(volume_id),
            },
            (2, 2),
        )
        .unwrap();
    assert_eq!(
        session.project().objects()[0].volumes()[0].filament(),
        Some(2)
    );
    let text = session
        .add_text_volume(0, ProjectVolumeType::ModelPart, &settings("T"), None)
        .unwrap();
    assert!(session.close_text_volume(0, text, " \n").unwrap());
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 1);
    assert_eq!(object.filament(), Some(2));
    assert_eq!(object.volumes()[0].filament(), None);
    assert_eq!(
        session
            .project()
            .object_options(0)
            .get("wall_loops")
            .map(String::as_str),
        Some("3")
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let xml = read_entry(&saved, "Metadata/model_settings.config");
    let object_xml = object_block(&xml, "cut-prism.stl");
    assert!(
        object_xml.contains(r#"<metadata key="extruder" value="2"/>"#),
        "{object_xml}"
    );
    assert!(
        object_xml.contains(r#"<metadata key="wall_loops" value="3"/>"#),
        "{object_xml}"
    );
    let part_xml = part_block(&xml, "cut-prism.stl");
    assert!(!part_xml.contains(r#"key="wall_loops""#), "{part_xml}");
    assert!(!part_xml.contains(r#"key="extruder""#), "{part_xml}");
    assert_oracle_like_native("emboss-text-delete-settings", &mut session, saved, 1);

    assert_eq!(
        session.delete_volume(0, 0).unwrap(),
        DeleteVolumeOutcome::LastSolidPart
    );
    assert_eq!(session.project().objects()[0].volumes().len(), 1);

    let mut cut = session_with_font(read(PRISM));
    cut.cut_with_plug(
        (0, 0),
        6.0,
        CutPlug {
            style: CutPlugStyle::Prism,
            shape: CutPlugShape::Circle,
            center: [135.5, 136.0],
            radius: 2.0,
            depth: 2.0,
            radius_tolerance: 0.2,
            height_tolerance: 0.2,
            z_angle: 0.0,
        },
        false,
    )
    .unwrap();
    assert!(cut.project().objects()[0].is_cut());
    let negative = cut
        .add_text_volume(0, ProjectVolumeType::NegativeVolume, &settings("N"), None)
        .unwrap();
    let before = cut.project().objects()[0].volumes().len();
    assert_eq!(
        cut.delete_volume(0, negative).unwrap(),
        DeleteVolumeOutcome::PartOfCut {
            connector: false,
            solid: false,
            negative: true,
        }
    );
    assert_eq!(cut.project().objects()[0].volumes().len(), before);
}

#[test]
fn emboss_text_painting_survives_mesh_replacement_and_ignores_extra_facets() {
    let mut session = session_with_font(read(PRISM));
    session
        .translate_instance(0, 0, [-60.0, -60.0, 0.0])
        .unwrap();
    let object = session.add_text_object(&settings("Paint"), None).unwrap();
    let object_id = session.project().objects()[object].id();
    let volume_id = session.project().objects()[object].volumes()[0].id();
    let (triangles, hit) = {
        let volume = &session.project().objects()[object].volumes()[0];
        let triangles = volume.mesh().triangles().len();
        let last = volume.mesh().triangles()[triangles - 1];
        let vertices = volume.mesh().vertices();
        let mut point = Point3d::new(0.0, 0.0, 0.0);
        for index in last {
            let vertex = vertices[index as usize];
            point = Point3d::new(point.x + vertex.x, point.y + vertex.y, point.z + vertex.z);
        }
        (
            triangles,
            [
                (point.x / 3.0) as f32,
                (point.y / 3.0) as f32,
                (point.z / 3.0) as f32,
            ],
        )
    };
    session
        .paint_facets(
            (object_id, volume_id),
            PaintChannel::Color,
            (triangles - 1, hit),
            (PaintTool::Triangle, 1),
        )
        .unwrap();
    session
        .release_paint(object_id, PaintChannel::Color)
        .unwrap();
    session.close_paint_tool(object_id, PaintChannel::Color);
    assert!(
        session
            .painted_facets(object_id, volume_id, PaintChannel::Color)
            .unwrap()
            .counts[1]
            > 0
    );
    let model_entry = |bytes: &[u8], painted: bool| {
        let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        archive
            .file_names()
            .find(|path| {
                path.starts_with("3D/Objects/")
                    && path.ends_with(".model")
                    && !path.contains("cut-prism")
                    && (!painted || read_entry(bytes, path).contains("paint_color="))
            })
            .unwrap()
            .to_owned()
    };
    let initial = session.save_project(&ConfigOverrides::default()).unwrap();
    let initial_attrs = triangle_attributes(&read_entry(&initial, &model_entry(&initial, true)));
    let painted_attr = initial_attrs[triangles - 1].clone();
    assert!(painted_attr.is_some());

    session
        .update_text_volume(object, 0, &settings("Paint and longer"))
        .unwrap();
    assert!(
        session
            .painted_facets(object_id, volume_id, PaintChannel::Color)
            .unwrap()
            .counts[1]
            > 0
    );
    let longer = session.save_project(&ConfigOverrides::default()).unwrap();
    let longer_attrs = triangle_attributes(&read_entry(&longer, &model_entry(&longer, true)));
    assert_eq!(longer_attrs[triangles - 1], painted_attr);
    assert!(longer_attrs.len() > triangles);

    session
        .update_text_volume(object, 0, &settings("A"))
        .unwrap();
    let short_triangles = session.project().objects()[object].volumes()[0]
        .mesh()
        .triangles()
        .len();
    assert!(short_triangles < triangles);
    let counts = session
        .painted_facets(object_id, volume_id, PaintChannel::Color)
        .unwrap()
        .counts;
    assert!(counts.iter().all(|&count| count == 0), "{counts:?}");
    let shorter = session.save_project(&ConfigOverrides::default()).unwrap();
    let shorter_attrs = triangle_attributes(&read_entry(&shorter, &model_entry(&shorter, false)));
    assert!(
        shorter_attrs.iter().all(Option::is_none),
        "{shorter_attrs:?}"
    );
    assert_oracle_like_native("emboss-text-painted-short", &mut session, shorter, 1);
}
