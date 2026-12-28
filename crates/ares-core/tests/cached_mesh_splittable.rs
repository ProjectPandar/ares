//! `ModelVolume::is_splittable` (`Model.cpp:2703-2710`) and
//! `its_is_splittable` (`MeshSplitImpl.hpp:203-215`) with the flat
//! `VertexFaceIndex` neighbour relation (`MeshSplitImpl.hpp:233-272`).

use ares_core::{InputFormat, Model, PlaterSession, Point3, Triangle};

fn triangle(a: Point3, b: Point3, c: Point3) -> Triangle {
    Triangle::new([a, b, c])
}

#[test]
fn same_direction_shared_edge_is_two_patches() {
    let a = Point3::new(0.0, 0.0, 0.0);
    let b = Point3::new(1.0, 0.0, 0.0);
    let c = Point3::new(0.0, 1.0, 0.0);
    let d = Point3::new(0.0, -1.0, 0.0);
    // Both faces traverse a -> b; create_face_neighbors_index requires the
    // opposite direction, so these are two patches (as its_is_splittable sees).
    let model = Model::new(InputFormat::Stl, vec![triangle(a, b, c), triangle(a, b, d)]);
    assert!(model.is_splittable());
}

#[test]
fn opposite_direction_shared_edge_is_one_patch() {
    let a = Point3::new(0.0, 0.0, 0.0);
    let b = Point3::new(1.0, 0.0, 0.0);
    let c = Point3::new(0.0, 1.0, 0.0);
    let d = Point3::new(0.0, -1.0, 0.0);
    let model = Model::new(InputFormat::Stl, vec![triangle(a, b, c), triangle(b, a, d)]);
    assert!(!model.is_splittable());
}

#[test]
fn disconnected_triangles_are_two_patches() {
    let model = Model::new(
        InputFormat::Stl,
        vec![
            triangle(
                Point3::new(0.0, 0.0, 0.0),
                Point3::new(1.0, 0.0, 0.0),
                Point3::new(0.0, 1.0, 0.0),
            ),
            triangle(
                Point3::new(2.0, 0.0, 0.0),
                Point3::new(3.0, 0.0, 0.0),
                Point3::new(2.0, 1.0, 0.0),
            ),
        ],
    );
    assert!(model.is_splittable());
}

#[test]
fn split_parts_replaces_cached_splittability() {
    let mut session = PlaterSession::load(
        include_bytes!("../../../tests/parity/planar-cut/split-flat-solid-sheet2.3mf").to_vec(),
    )
    .unwrap();
    assert!(session.project().objects()[0].volumes()[0].is_splittable());
    session.split_to_parts(0, 0).unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 1);
    assert!(!object.volumes()[0].is_splittable());
}
