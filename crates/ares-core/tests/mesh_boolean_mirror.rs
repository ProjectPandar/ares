//! Mirrored parts and mirrored instances: the boolean runs in object coordinates.

use std::io::{Cursor, Read, Write};

use ares_core::{
    MeshBooleanOperation, MeshBooleanOutcome, MeshBooleanRequest, PlaterSession, Point3d,
    Transform3d,
};

const CROSSING: &[u8] = include_bytes!("../../../tests/parity/mesh-boolean/crossing.3mf");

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

/// Only the overlay component mirrors X while keeping its world box (`[15,25]` in X).
fn one_part_mirrored() -> Vec<u8> {
    rewrite_member(CROSSING, "3D/3dmodel.model", |xml| {
        xml.replace(
            "p:path=\"/3D/Objects/overlay-box.stl_2.model\" objectid=\"2\" p:UUID=\"00020000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"",
            "p:path=\"/3D/Objects/overlay-box.stl_2.model\" objectid=\"2\" p:UUID=\"00020000-b206-40ff-9872-83e8017abed1\" transform=\"-1 0 0 0 1 0 0 0 1 40 0 0\"",
        )
    })
}

/// Both component transforms mirror X and keep the same world boxes as `crossing.3mf`.
fn both_parts_mirrored() -> Vec<u8> {
    rewrite_member(CROSSING, "3D/3dmodel.model", |xml| {
        xml.replace(
            "p:path=\"/3D/Objects/base-box.stl_1.model\" objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"",
            "p:path=\"/3D/Objects/base-box.stl_1.model\" objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"-1 0 0 0 1 0 0 0 1 20 0 0\"",
        )
        .replace(
            "p:path=\"/3D/Objects/overlay-box.stl_2.model\" objectid=\"2\" p:UUID=\"00020000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"",
            "p:path=\"/3D/Objects/overlay-box.stl_2.model\" objectid=\"2\" p:UUID=\"00020000-b206-40ff-9872-83e8017abed1\" transform=\"-1 0 0 0 1 0 0 0 1 40 0 0\"",
        )
    })
}

fn instance_mirrored() -> Vec<u8> {
    rewrite_member(CROSSING, "3D/3dmodel.model", |xml| {
        xml.replace(
            "<item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 110 0\"",
            "<item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"-1 0 0 0 1 0 0 0 1 110 110 0\"",
        )
    })
}

fn translation(transform: Transform3d) -> [f64; 3] {
    let m = transform.to_column_major();
    [m[12], m[13], m[14]]
}

fn object_mesh(session: &PlaterSession, volume: usize) -> (Vec<[u32; 3]>, Vec<[u32; 3]>) {
    let item = &session.project().objects()[0].volumes()[volume];
    let vertices = item
        .mesh()
        .vertices()
        .iter()
        .map(|p| [p.x as f32, p.y as f32, p.z as f32].map(f32::to_bits))
        .collect();
    (vertices, item.mesh().triangles().to_vec())
}

fn volume(session: &PlaterSession, volume: usize) -> f64 {
    let item = &session.project().objects()[0].volumes()[volume];
    let transform = item.transform();
    let vertices: Vec<[f64; 3]> = item
        .mesh()
        .vertices()
        .iter()
        .map(|&point| {
            let p = transform.transform_point(Point3d::new(point.x, point.y, point.z));
            [p.x, p.y, p.z]
        })
        .collect();
    let mut sum = 0.0;
    for &[a, b, c] in item.mesh().triangles() {
        let (p, q, r) = (
            vertices[a as usize],
            vertices[b as usize],
            vertices[c as usize],
        );
        sum += p[0] * (q[1] * r[2] - q[2] * r[1]) - p[1] * (q[0] * r[2] - q[2] * r[0])
            + p[2] * (q[0] * r[1] - q[1] * r[0]);
    }
    sum / 6.0
}

fn run(bytes: Vec<u8>, operation: MeshBooleanOperation) -> PlaterSession {
    let mut session = PlaterSession::load(bytes).unwrap();
    let outcome = session
        .mesh_boolean(MeshBooleanRequest {
            object: 0,
            source: 0,
            tool: 1,
            operation,
            delete_input: true,
            keep_painting: false,
        })
        .unwrap();
    assert!(
        matches!(outcome, MeshBooleanOutcome::Applied { new_volume: 0, .. }),
        "{operation:?}: {outcome:?}"
    );
    session
}

// ARD-0142: User-approved divergence: a mirrored part (2027-01-01).
// One mirrored part gives the right solids through the public session call.
#[test]
fn one_mirrored_part_gives_the_same_solid_in_object_coordinates() {
    for (operation, expected) in [
        (MeshBooleanOperation::Union, 4300.0),
        (MeshBooleanOperation::Difference, 3700.0),
        (MeshBooleanOperation::Intersection, 300.0),
    ] {
        let plain = run(CROSSING.to_vec(), operation);
        let mirrored = run(one_part_mirrored(), operation);
        assert!((volume(&plain, 0) - expected).abs() < 0.05, "{operation:?}");
        assert!(
            (volume(&mirrored, 0) - expected).abs() < 0.05,
            "{operation:?}"
        );
    }
}

// ARD-0142: User-approved divergence: a mirrored part (2027-01-01).
#[test]
fn both_mirrored_parts_give_the_same_solid_in_object_coordinates() {
    for (operation, expected) in [
        (MeshBooleanOperation::Union, 4300.0),
        (MeshBooleanOperation::Difference, 3700.0),
        (MeshBooleanOperation::Intersection, 300.0),
    ] {
        let plain = run(CROSSING.to_vec(), operation);
        let mirrored = run(both_parts_mirrored(), operation);
        assert!((volume(&plain, 0) - expected).abs() < 0.05);
        assert!(
            (volume(&mirrored, 0) - expected).abs() < 0.05,
            "{operation:?}"
        );
        let plain_part = &plain.project().objects()[0].volumes()[0];
        let mirrored_part = &mirrored.project().objects()[0].volumes()[0];
        assert_eq!(mirrored_part.name(), plain_part.name());
        assert_eq!(mirrored_part.volume_type(), plain_part.volume_type());
        assert!(
            translation(mirrored_part.transform())
                .iter()
                .zip(translation(plain_part.transform()))
                .all(|(a, b)| (a - b).abs() < 1e-3),
            "{operation:?}"
        );
        assert!(
            translation(mirrored.project().objects()[0].instances()[0].transform())
                .iter()
                .zip(translation(
                    plain.project().objects()[0].instances()[0].transform()
                ))
                .all(|(a, b)| (a - b).abs() < 1e-3),
            "{operation:?}"
        );
    }
}

#[test]
fn a_mirrored_instance_leaves_the_result_identical_in_object_coordinates() {
    for operation in [
        MeshBooleanOperation::Union,
        MeshBooleanOperation::Difference,
        MeshBooleanOperation::Intersection,
    ] {
        let plain = run(CROSSING.to_vec(), operation);
        let mirrored = run(instance_mirrored(), operation);
        assert_eq!(
            object_mesh(&mirrored, 0),
            object_mesh(&plain, 0),
            "{operation:?}"
        );
        let plain_part = &plain.project().objects()[0].volumes()[0];
        let mirrored_part = &mirrored.project().objects()[0].volumes()[0];
        assert_eq!(
            mirrored_part.transform(),
            plain_part.transform(),
            "{operation:?}"
        );
        assert_eq!(mirrored_part.name(), plain_part.name());
        let instance = mirrored.project().objects()[0].instances()[0].transform();
        let m = instance.to_column_major();
        let det = m[0] * (m[5] * m[10] - m[9] * m[6]) - m[4] * (m[1] * m[10] - m[9] * m[2])
            + m[8] * (m[1] * m[6] - m[5] * m[2]);
        assert!(det < 0.0, "{det}");
        let plain_translation =
            translation(plain.project().objects()[0].instances()[0].transform());
        assert_eq!(translation(instance)[1], plain_translation[1]);
        assert_eq!(translation(instance)[2], plain_translation[2]);
    }
}
