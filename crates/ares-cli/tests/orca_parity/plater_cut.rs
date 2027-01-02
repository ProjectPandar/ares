//! Planar cut on multi-volume and multi-instance objects
//! (`docs/architecture/2026-12-22-plater-cut-multi-volume.md`):
//! `Cut::perform_with_plane` (`CutUtils.cpp:316-367`). Native slices the saved
//! post-cut project; Ares slices the session edits from the original.

use ares_core::{ConfigOverrides, PaintChannel, PlaterSession, ProjectVolumeType, paint_summary};

#[path = "plater_cut/connector_probe.rs"]
mod connector_probe;
#[path = "plater_cut/connector_validation.rs"]
mod connector_validation;
#[path = "plater_cut/cut_support.rs"]
mod cut_support;
#[path = "plater_cut/keep_paint.rs"]
mod keep_paint;
#[path = "plater_cut/keep_paint_identity.rs"]
mod keep_paint_identity;
#[path = "plater_cut/keep_paint_support.rs"]
mod keep_paint_support;
#[path = "plater_cut/plane.rs"]
mod plane;
#[path = "plater_cut/plane_tools.rs"]
mod plane_tools;

use super::super::plater_archive::rewrite_archive;
use super::assert_oracle_like_native;
use crate::runner::repo_root;

const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";

fn read(path: &str) -> Vec<u8> {
    std::fs::read(repo_root().join(path)).unwrap()
}

fn translation(session: &PlaterSession, object: usize, instance: usize) -> [f64; 3] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

#[test]
fn plater_cut_multi_instance_like_native() {
    let mut session = PlaterSession::load(read(PRISM)).unwrap();
    session.increase_instances(0, 1).unwrap();
    assert_eq!(session.plates()[0].instances, vec![(0, 0), (0, 1)]);
    let source_0 = translation(&session, 0, 0);
    let source_1 = translation(&session, 0, 1);
    session.cut((0, 0), 5.0, [true, true], false).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    for object in objects {
        assert_eq!(object.instances().len(), 2);
    }
    assert_eq!(translation(&session, 0, 0), [source_0[0], source_0[1], 1.0]);
    assert_eq!(translation(&session, 0, 1), [source_1[0], source_1[1], 1.0]);
    assert_eq!(translation(&session, 1, 0), source_0);
    assert_eq!(translation(&session, 1, 1), source_1);
    assert_eq!(
        session.plates()[0].instances,
        vec![(0, 0), (0, 1), (1, 0), (1, 1)]
    );
    // Native CLI refuses overlapping toolpaths; separate the two result
    // objects on the plate before asking Native to slice the oracle.
    for instance in 0..2 {
        session
            .translate_instance(1, instance, [-80.0, 0.0, 0.0])
            .unwrap();
    }
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-multi-instance", &mut session, oracle, 1);
}

#[test]
fn plater_cut_multivolume_modifier_like_native() {
    let mut session = PlaterSession::load(read(MULTIVOLUME)).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    session.cut((0, 0), 5.0, [true, true], false).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    for object in objects {
        assert_eq!(object.instances().len(), 1);
        assert_eq!(object.volumes().len(), 2);
        assert_eq!(
            object.volumes()[0].volume_type(),
            ProjectVolumeType::ModelPart
        );
        assert_eq!(
            object.volumes()[1].volume_type(),
            ProjectVolumeType::NegativeVolume
        );
    }
    assert_eq!(translation(&session, 0, 0), [80.0, 50.0, 1.0]);
    assert_eq!(translation(&session, 1, 0), [80.0, 50.0, 6.0]);
    session.translate_instance(1, 0, [80.0, 0.0, 0.0]).unwrap();
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-multivolume-modifier", &mut session, oracle, 1);
}

fn multivolume_with_modifier_at_x100() -> Vec<u8> {
    let input = read(MULTIVOLUME);
    rewrite_archive(&input, |name, text| {
        (name == "3D/3dmodel.model").then(|| {
            let from = "transform=\"1 0 0 0 1 0 0 0 1 10 0 0\"";
            let to = "transform=\"1 0 0 0 1 0 0 0 1 100 0 0\"";
            assert!(
                text.contains(from),
                "3dmodel has no x=10 modifier component"
            );
            text.replacen(from, to, 1)
        })
    })
}

fn painted_prism() -> Vec<u8> {
    let input = read(PRISM);
    rewrite_archive(&input, |name, text| {
        (name == "3D/Objects/cut-prism.stl_1.model").then(|| {
            let from = "<triangle v1=\"0\" v2=\"1\" v3=\"2\"/>";
            let to = "<triangle v1=\"0\" v2=\"1\" v3=\"2\" paint_seam=\"4\"/>";
            assert!(text.contains(from), "prism mesh has no first triangle");
            text.replacen(from, to, 1)
        })
    })
}

#[test]
fn plater_cut_multivolume_drops_nonintersecting_modifier_like_native() {
    let mut session = PlaterSession::load(multivolume_with_modifier_at_x100()).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    session.cut((0, 0), 5.0, [true, true], false).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    for object in objects {
        assert_eq!(object.volumes().len(), 1);
        assert_eq!(
            object.volumes()[0].volume_type(),
            ProjectVolumeType::ModelPart
        );
    }
    session.translate_instance(1, 0, [80.0, 0.0, 0.0]).unwrap();
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-multivolume-dropped-modifier", &mut session, oracle, 1);
}

#[test]
fn plater_cut_multi_instance_painted_keeps_paint() {
    let mut session = PlaterSession::load(painted_prism()).unwrap();
    session.increase_instances(0, 1).unwrap();
    session.cut((0, 0), 5.0, [true, true], true).unwrap();
    let summary = paint_summary(session.project(), &[]).unwrap();
    let objects = summary["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 2);
    let painted = objects
        .iter()
        .flat_map(|object| object["volumes"].as_array().unwrap())
        .map(|volume| volume["painted_facets_total"].as_u64().unwrap())
        .sum::<u64>();
    assert!(painted > 0, "cut lost all painted facets: {summary}");
}

fn saved_model_entries(project: &[u8]) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(project)).unwrap();
    (0..archive.len())
        .filter_map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            if !entry.name().starts_with("3D/Objects/") {
                return None;
            }
            let mut text = String::new();
            std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
            Some(text)
        })
        .collect()
}

fn painted_multivolume() -> Vec<u8> {
    use std::io::{Cursor, Read, Write};

    let input = read(MULTIVOLUME);
    let mut source = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_string();
        let compression = entry.compression();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let mut copy_model = false;
        if let Ok(mut text) = std::str::from_utf8(&bytes).map(str::to_owned) {
            match name.as_str() {
                "3D/Objects/cut-prism.stl_1.model" => {
                    let from = "<triangle v1=\"0\" v2=\"1\" v3=\"2\"/>";
                    let to = "<triangle v1=\"0\" v2=\"1\" v3=\"2\" paint_seam=\"4\"/>";
                    assert!(text.contains(from), "prism mesh has no first triangle");
                    bytes = text.replace(from, to).into_bytes();
                    copy_model = true;
                }
                "3D/3dmodel.model" => {
                    let path = "p:path=\"/3D/Objects/cut-prism.stl_1.model\"";
                    let last = text.rfind(path).expect("second component path");
                    text.replace_range(
                        last..last + path.len(),
                        "p:path=\"/3D/Objects/cut-prism.stl_2.model\"",
                    );
                    bytes = text.into_bytes();
                }
                "3D/_rels/3dmodel.model.rels" => {
                    let extra = " <Relationship Target=\"/3D/Objects/cut-prism.stl_2.model\" Id=\"rel-2\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n</Relationships>";
                    bytes = text.replacen("</Relationships>", extra, 1).into_bytes();
                }
                _ => {}
            }
        }
        let options = zip::write::SimpleFileOptions::DEFAULT.compression_method(compression);
        output.start_file(&name, options).unwrap();
        output.write_all(&bytes).unwrap();
        if copy_model {
            output
                .start_file("3D/Objects/cut-prism.stl_2.model", options)
                .unwrap();
            output.write_all(&bytes).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn plater_cut_multi_instance_painted_drops_paint_like_native() {
    let mut session = PlaterSession::load(painted_prism()).unwrap();
    session.increase_instances(0, 1).unwrap();
    session.cut((0, 0), 5.0, [true, true], false).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    for object in objects {
        assert_eq!(object.instances().len(), 2);
    }
    for instance in 0..2 {
        session
            .translate_instance(1, instance, [-80.0, 0.0, 0.0])
            .unwrap();
    }
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(
        saved_model_entries(&oracle)
            .iter()
            .all(|text| !text.contains(" paint_")),
        "default keep_painting=false drops paint on a multi-instance cut"
    );
    assert_oracle_like_native("cut-multi-instance-painted", &mut session, oracle, 1);
}

#[test]
fn plater_cut_multivolume_painted_modifier_drops_paint_like_native() {
    let mut session = PlaterSession::load(painted_multivolume()).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    let modifier_painted = |session: &PlaterSession| {
        session
            .project()
            .objects()
            .iter()
            .flat_map(|object| object.volumes())
            .filter(|volume| volume.volume_type() == ProjectVolumeType::NegativeVolume)
            .all(|volume| volume.is_painted(PaintChannel::Seam))
    };
    assert!(
        modifier_painted(&session),
        "fixture modifier is not painted"
    );
    session.cut((0, 0), 5.0, [true, true], false).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    for object in objects {
        assert_eq!(object.volumes().len(), 2);
    }
    assert!(
        !modifier_painted(&session),
        "default keep_painting=false drops modifier paint"
    );
    session.translate_instance(1, 0, [80.0, 0.0, 0.0]).unwrap();
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert!(
        saved_model_entries(&oracle)
            .iter()
            .all(|text| !text.contains(" paint_")),
        "default keep_painting=false drops modifier paint on a multi-volume cut"
    );
    assert_oracle_like_native("cut-multivolume-painted-modifier", &mut session, oracle, 1);
}

#[test]
fn plater_cut_multivolume_parts_like_native() {
    let mut session = PlaterSession::load(read(MULTIVOLUME)).unwrap();
    session.cut_to_parts((0, 0), 5.0, false).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 1);
    let object = &objects[0];
    assert_eq!(object.instances().len(), 1);
    assert_eq!(object.volumes().len(), 3);
    assert_eq!(
        object
            .volumes()
            .iter()
            .map(|volume| volume.volume_type())
            .collect::<Vec<_>>(),
        vec![
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::NegativeVolume,
        ]
    );
    assert!(object.volumes()[0].name().ends_with("_A"));
    assert!(object.volumes()[1].name().ends_with("_B"));
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-multivolume-parts", &mut session, oracle, 1);
}

#[test]
fn plater_cut_rotated_moved_instance_height_like_native() {
    let mut session = PlaterSession::load(read(PRISM)).unwrap();
    session.set_absolute_rotation(0, 0, 2, 30.0).unwrap();
    session.translate_instance(0, 0, [12.0, -7.0, 0.0]).unwrap();
    session.cut((0, 0), 5.0, [true, true], false).unwrap();
    session.translate_instance(1, 0, [80.0, 0.0, 0.0]).unwrap();
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-rotated-moved-height", &mut session, oracle, 1);
}

#[test]
fn plater_cut_keeps_each_other_instances_relative_z_rotation() {
    let mut session = PlaterSession::load(read(PRISM)).unwrap();
    session.increase_instances(0, 1).unwrap();
    session.set_absolute_rotation(0, 0, 2, 30.0).unwrap();
    session.set_absolute_rotation(0, 1, 2, 60.0).unwrap();
    session.cut((0, 0), 5.0, [true, true], false).unwrap();
    for object in 0..2 {
        let selected = session.absolute_rotation(object, 0).unwrap();
        let other = session.absolute_rotation(object, 1).unwrap();
        assert!(
            selected[2].abs() < 1e-4,
            "object {object} selected {selected:?}"
        );
        assert!(
            (other[2] - 30.0).abs() < 1e-4,
            "object {object} other keeps its 30 degree relative turn: {other:?}"
        );
    }
}
