//! Tool deletion follows the object list rules (`GUI_ObjectList.cpp:3037-3095`).

use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, CutDowel, CutDowelShape, DeleteVolumeOutcome, MeshBooleanOperation,
    MeshBooleanOutcome, MeshBooleanRequest, PlaterSession, Point3d, ProjectVolumeType,
};

const CROSSING: &[u8] = include_bytes!("../../../tests/parity/mesh-boolean/crossing.3mf");
const CUT_CUBE: &[u8] = include_bytes!("../../../tests/parity/h2c-startup-hotend.3mf");

fn rewrite_member(bytes: &[u8], name: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let member_name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if member_name == name {
            data = edit(&String::from_utf8(data).unwrap()).into_bytes();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(member_name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn request(operation: MeshBooleanOperation) -> MeshBooleanRequest {
    MeshBooleanRequest {
        object: 0,
        source: 0,
        tool: 1,
        operation,
        delete_input: false,
        keep_painting: false,
    }
}

fn modifier_source_with_only_solid_tool() -> Vec<u8> {
    rewrite_member(CROSSING, "Metadata/model_settings.config", |xml| {
        xml.replace(
            "<part id=\"1\" subtype=\"normal_part\">",
            "<part id=\"1\" subtype=\"modifier_part\">",
        )
    })
}

#[test]
fn union_refuses_deleting_the_only_solid_tool_part() {
    let mut session = PlaterSession::load(modifier_source_with_only_solid_tool()).unwrap();
    let tool_id = session.project().objects()[0].volumes()[1].id();
    let source_id = session.project().objects()[0].volumes()[0].id();
    let outcome = session
        .mesh_boolean(request(MeshBooleanOperation::Union))
        .unwrap();
    let MeshBooleanOutcome::Applied {
        new_volume,
        new_volume_id,
        tool_deletion,
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(tool_deletion, Some(DeleteVolumeOutcome::LastSolidPart));
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 2);
    let tool = object
        .volumes()
        .iter()
        .find(|volume| volume.id() == tool_id)
        .expect("the refused tool stays");
    assert_eq!(tool.name(), "overlay-box.stl");
    assert_eq!(tool.volume_type(), ProjectVolumeType::ModelPart);
    let new_part = &object.volumes()[new_volume];
    assert_eq!(new_part.id(), new_volume_id);
    assert_eq!(new_part.name(), "base-box.stl - union");
    assert_eq!(new_part.volume_type(), ProjectVolumeType::ParameterModifier);
    assert!(
        object
            .volumes()
            .iter()
            .all(|volume| volume.id() != source_id)
    );
}

fn cut_object_pair(session: &mut PlaterSession) -> (usize, usize, usize, ProjectVolumeType, bool) {
    let center = {
        let object = &session.project().objects()[0];
        let instance = object.instances()[0].transform();
        let volume = &object.volumes()[0];
        let matrix = instance.then(volume.transform());
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        for vertex in volume.mesh().vertices() {
            let point = matrix.transform_point(*vertex);
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
        [
            (min[0] + max[0]) / 2.0,
            (min[1] + max[1]) / 2.0,
            (min[2] + max[2]) / 2.0,
        ]
    };
    session
        .cut_with_dowel(
            (0, 0),
            center[2],
            CutDowel {
                center: [center[0], center[1]],
                radius: 1.0,
                depth_per_side: 1.0,
                radius_tolerance: 0.1,
                height_tolerance: 0.1,
                shape: CutDowelShape::Square,
                z_angle: 0.0,
            },
            false,
        )
        .unwrap();
    let object = session
        .project()
        .objects()
        .iter()
        .position(|object| object.is_cut())
        .expect("a cut object");
    let item = &session.project().objects()[object];
    let source = item
        .volumes()
        .iter()
        .position(|volume| {
            volume.volume_type() == ProjectVolumeType::ModelPart && !volume.is_cut_connector()
        })
        .expect("a solid part");
    let tool = item
        .volumes()
        .iter()
        .position(|volume| {
            volume.volume_type() == ProjectVolumeType::NegativeVolume && !volume.is_cut_connector()
        })
        .or_else(|| {
            item.volumes()
                .iter()
                .enumerate()
                .position(|(index, volume)| {
                    index != source
                        && matches!(
                            volume.volume_type(),
                            ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
                        )
                })
        })
        .expect("a second part");
    let kind = item.volumes()[tool].volume_type();
    let connector = item.volumes()[tool].is_cut_connector();
    (object, source, tool, kind, connector)
}

#[test]
fn union_on_a_cut_object_refuses_tool_deletion() {
    let mut session = PlaterSession::load(CUT_CUBE.to_vec()).unwrap();
    let (object, source, tool, kind, connector) = cut_object_pair(&mut session);
    let count = session.project().objects()[object].volumes().len();
    let tool_id = session.project().objects()[object].volumes()[tool].id();
    let source_id = session.project().objects()[object].volumes()[source].id();
    let outcome = session
        .mesh_boolean(MeshBooleanRequest {
            object,
            source,
            tool,
            operation: MeshBooleanOperation::Union,
            delete_input: false,
            keep_painting: false,
        })
        .unwrap();
    let MeshBooleanOutcome::Applied {
        new_volume_id,
        tool_deletion,
        ..
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(
        tool_deletion,
        Some(DeleteVolumeOutcome::PartOfCut {
            connector,
            solid: kind == ProjectVolumeType::ModelPart,
            negative: kind == ProjectVolumeType::NegativeVolume,
        })
    );
    let item = &session.project().objects()[object];
    assert_eq!(item.volumes().len(), count);
    assert!(item.volumes().iter().any(|volume| volume.id() == tool_id));
    assert!(
        item.volumes()
            .iter()
            .any(|volume| volume.id() == new_volume_id)
    );
    assert!(!item.volumes().iter().any(|volume| volume.id() == source_id));
}

#[test]
fn union_moves_the_last_part_settings_to_the_object() {
    let mut session = PlaterSession::load(CROSSING.to_vec()).unwrap();
    session
        .set_volume_option(0, 0, "wall_loops", Some("5"))
        .unwrap();
    let outcome = session
        .mesh_boolean(request(MeshBooleanOperation::Union))
        .unwrap();
    let MeshBooleanOutcome::Applied {
        tool_deletion,
        new_volume,
        ..
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(tool_deletion, Some(DeleteVolumeOutcome::Deleted));
    assert_eq!(
        session
            .project()
            .object_config(0)
            .get("wall_loops")
            .map(String::as_str),
        Some("5")
    );
    assert!(
        !session
            .project()
            .volume_options(0, new_volume)
            .contains_key("wall_loops")
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(saved)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let (object, part) = xml.split_once("<part ").expect("a part section");
    assert!(
        object.contains("key=\"wall_loops\" value=\"5\""),
        "{object}"
    );
    assert!(!part.contains("wall_loops"), "{part}");
}

#[test]
fn mesh_boolean_works_on_an_object_with_several_copies() {
    let mut session = PlaterSession::load(CROSSING.to_vec()).unwrap();
    session.increase_instances(0, 1).unwrap();
    session
        .rotate_instance(0, 1, [0.0, 0.0, std::f64::consts::FRAC_PI_2])
        .unwrap();
    assert_eq!(session.project().objects()[0].instances().len(), 2);
    let outcome = session
        .mesh_boolean(request(MeshBooleanOperation::Union))
        .unwrap();
    let MeshBooleanOutcome::Applied {
        new_volume,
        tool_deletion,
        ..
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(tool_deletion, Some(DeleteVolumeOutcome::Deleted));
    let object = &session.project().objects()[0];
    assert_eq!(object.instances().len(), 2);
    assert_eq!(object.volumes().len(), 1);
    assert_eq!(new_volume, 0);
    let part = &object.volumes()[0];
    for instance in object.instances() {
        let matrix = instance.transform().then(part.transform());
        let min_z = part
            .mesh()
            .vertices()
            .iter()
            .map(|&point| {
                matrix
                    .transform_point(Point3d::new(point.x, point.y, point.z))
                    .z
            })
            .fold(f64::MAX, f64::min);
        assert!(min_z.abs() < 1e-4, "copy min z {min_z}");
    }
}
