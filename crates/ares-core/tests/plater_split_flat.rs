//! Flat sheet pieces in split to parts and split to objects
//! (`ModelVolume::split`, `Model.cpp:2965-3027`; `ModelObject::split`,
//! `Model.cpp:2220-2347`; `Plater.cpp:11002-11035`).

use ares_core::{PlaterSession, ProjectVolumeType, SliceError};

const SOLID_SHEET2: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-flat-solid-sheet2.3mf");
const SOLID_SHEET4: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-flat-solid-sheet4.3mf");
const SOLIDS_SHEET: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-flat-two-solids-sheet.3mf");
const TWO_SHEETS: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-flat-two-sheets.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

fn volume_triangles(session: &PlaterSession, object: usize, volume: usize) -> usize {
    session.project().objects()[object].volumes()[volume]
        .mesh()
        .triangles()
        .len()
}

fn object_volume_names(session: &PlaterSession, object: usize) -> Vec<String> {
    session.project().objects()[object]
        .volumes()
        .iter()
        .map(|volume| volume.name().to_owned())
        .collect()
}

#[test]
fn split_to_parts_drops_every_flat_piece() {
    // One solid + one flat sheet drops the sheet; the remaining solid is named _1.
    for (bytes, triangles) in [(SOLID_SHEET2, 12), (SOLID_SHEET4, 12)] {
        let mut session = load(bytes);
        let old_id = session.project().objects()[0].volumes()[0].id();
        session.split_to_parts(0, 0).unwrap();
        let object = &session.project().objects()[0];
        assert_eq!(object.volumes().len(), 1);
        assert_eq!(object.volumes()[0].name(), "cut-prism.stl_1");
        assert_eq!(
            object.volumes()[0].volume_type(),
            ProjectVolumeType::ModelPart
        );
        assert_eq!(object.volumes()[0].mesh().triangles().len(), triangles);
        assert!(object.volumes()[0].id() > old_id);
        assert!(!object.volumes()[0].is_splittable());
    }

    // Two solids + one flat sheet drops the sheet and keeps both solids as _1, _2.
    let mut session = load(SOLIDS_SHEET);
    session.split_to_parts(0, 0).unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 2);
    assert_eq!(
        object_volume_names(&session, 0),
        ["cut-prism.stl_1", "cut-prism.stl_2"]
    );
    assert_eq!(volume_triangles(&session, 0, 0), 12);
    assert_eq!(volume_triangles(&session, 0, 1), 12);

    // No solid piece: nothing changes, and is_splittable is still the gate.
    let mut session = load(TWO_SHEETS);
    let before = session.project().objects()[0].volumes()[0].id();
    assert!(session.project().objects()[0].volumes()[0].is_splittable());
    session.split_to_parts(0, 0).unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 1);
    assert_eq!(object.volumes()[0].id(), before);
    assert_eq!(object.volumes()[0].name(), "cut-prism.stl");
    assert_eq!(volume_triangles(&session, 0, 0), 4);
}

#[test]
fn split_to_parts_refusal_uses_is_splittable() {
    let mut session = load(include_bytes!(
        "../../../tests/parity/planar-cut/drop-parts.3mf"
    ));
    assert!(!session.project().objects()[0].volumes()[1].is_splittable());
    let error = session.split_to_parts(0, 1).unwrap_err();
    assert!(matches!(error, SliceError::InvalidInput(_)));
    assert_eq!(
        error.to_string(),
        "The target object contains only one part and can not be split."
    );
}

#[test]
fn split_to_objects_flat_rows_follow_native() {
    // One result only: warning, the source object is left unchanged.
    let mut session = load(SOLID_SHEET2);
    let before = session.project().objects()[0].clone();
    let error = session.split_to_objects(0, false).unwrap_err();
    assert_eq!(error.to_string(), "The selected object couldn't be split.");
    assert_eq!(session.project().objects(), &[before]);

    // Two results: the flat sheet with 4+ triangles is kept as its own object.
    let mut session = load(SOLID_SHEET4);
    session.split_to_objects(0, false).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    assert_eq!(
        session
            .project()
            .objects()
            .iter()
            .map(|object| object.name())
            .collect::<Vec<_>>(),
        ["cut-prism.stl_1", "cut-prism.stl_2"]
    );
    assert_eq!(volume_triangles(&session, 0, 0), 12);
    assert_eq!(volume_triangles(&session, 1, 0), 4);

    // Two solids + a 2-triangle sheet: the sheet is dropped, both solids remain.
    let mut session = load(SOLIDS_SHEET);
    session.split_to_objects(0, false).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    assert_eq!(volume_triangles(&session, 0, 0), 12);
    assert_eq!(volume_triangles(&session, 1, 0), 12);

    // Zero results: new_objects.size() == 0 takes the else branch, removing the object.
    let mut session = load(TWO_SHEETS);
    session.split_to_objects(0, false).unwrap();
    assert!(session.project().objects().is_empty());
    assert!(session.plates()[0].instances.is_empty());
}
