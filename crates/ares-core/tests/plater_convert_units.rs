//! Object menu Transform ▸ Convert units (`Plater::convert_unit`, `Model.cpp:2013-2077`):
//! a single volume scales its mesh by the conversion factor, scales the offset and
//! sets the source unit flag; the loaded object is grounded (`load_model_objects`).

use ares_core::{ConversionType, PlaterSession, StlUnit};

const SMALL_PADDING: &[u8] =
    include_bytes!("../../../tests/parity/arachne-fuzzy-f1/small-padding.3mf");

fn load() -> PlaterSession {
    PlaterSession::load(SMALL_PADDING.to_vec()).unwrap()
}

fn volume_bounds(session: &PlaterSession) -> ([f64; 3], [f64; 3]) {
    let mesh = session.project().objects()[0].volumes()[0].mesh();
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in mesh.vertices() {
        let values = [vertex.x, vertex.y, vertex.z];
        for axis in 0..3 {
            min[axis] = min[axis].min(values[axis]);
            max[axis] = max[axis].max(values[axis]);
        }
    }
    (min, max)
}

fn instance_offset(session: &PlaterSession) -> [f64; 3] {
    let matrix = session.instance_transform(0, 0).unwrap().to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

fn assert_close(actual: [f64; 3], expected: [f64; 3]) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() < 1e-5,
            "axis {axis}: {} != {}",
            actual[axis],
            expected[axis]
        );
    }
}

/// Native window 2.5.5 on the small-padding project, Convert from Inches, saved 3MF:
/// mesh ±10.1599998, part matrix identity, source_in_inches=1, item transform z 10.1599998.
#[test]
fn convert_from_inches_scales_the_volume_and_grounds_it_like_the_window() {
    let mut session = load();
    assert!(
        session
            .convert_units(&[0], &[], ConversionType::FromInches, &[])
            .unwrap()
    );
    let (min, max) = volume_bounds(&session);
    assert_close(min, [-10.16, -10.16, -10.16]);
    assert_close(max, [10.16, 10.16, 10.16]);
    assert_close(instance_offset(&session), [110.0, 110.0, 10.16]);
    assert_eq!(
        session.project().objects()[0].volumes()[0].converted_from(),
        Some(StlUnit::Inches)
    );
}

#[test]
fn restore_from_inches_returns_the_mesh_and_source_flag() {
    let mut session = load();
    session
        .convert_units(&[0], &[], ConversionType::FromInches, &[])
        .unwrap();
    assert!(
        session
            .convert_units(&[0], &[], ConversionType::ToInches, &[])
            .unwrap()
    );
    let (min, max) = volume_bounds(&session);
    assert_close(min, [-0.4, -0.4, -0.4]);
    assert_close(max, [0.4, 0.4, 0.4]);
    assert_close(instance_offset(&session), [110.0, 110.0, 0.4]);
    assert_eq!(
        session.project().objects()[0].volumes()[0].converted_from(),
        None
    );
}

/// Native window 2.5.5, Convert from Meters, saved 3MF: mesh ±400, source_in_meters=1,
/// item transform z 400.
#[test]
fn convert_from_meters_and_restore_match_the_window_numbers() {
    let mut session = load();
    assert!(
        session
            .convert_units(&[0], &[], ConversionType::FromMeters, &[])
            .unwrap()
    );
    let (min, max) = volume_bounds(&session);
    assert_close(min, [-400.0, -400.0, -400.0]);
    assert_close(max, [400.0, 400.0, 400.0]);
    assert_close(instance_offset(&session), [110.0, 110.0, 400.0]);
    assert_eq!(
        session.project().objects()[0].volumes()[0].converted_from(),
        Some(StlUnit::Meters)
    );
    assert!(
        session
            .convert_units(&[0], &[], ConversionType::ToMeters, &[])
            .unwrap()
    );
    let (min, max) = volume_bounds(&session);
    assert_close(min, [-0.4, -0.4, -0.4]);
    assert_close(max, [0.4, 0.4, 0.4]);
    assert_close(instance_offset(&session), [110.0, 110.0, 0.4]);
    assert_eq!(
        session.project().objects()[0].volumes()[0].converted_from(),
        None
    );
}

/// A part selection only converts the selected volume; its sibling keeps its mesh and
/// source flag (`ModelObject::convert_units`, `volume_idxs`).
#[test]
fn converting_one_part_leaves_the_other_part_unchanged() {
    let mut session = PlaterSession::load(
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/painted-beam/painted-split-beam-on.3mf"
        ))
        .unwrap(),
    )
    .unwrap();
    let before: Vec<_> = session.project().objects()[0]
        .volumes()
        .iter()
        .map(|volume| {
            let mut min = [f64::INFINITY; 3];
            let mut max = [f64::NEG_INFINITY; 3];
            for vertex in volume.mesh().vertices() {
                for axis in 0..3 {
                    let value = [vertex.x, vertex.y, vertex.z][axis];
                    min[axis] = min[axis].min(value);
                    max[axis] = max[axis].max(value);
                }
            }
            (min, max)
        })
        .collect();
    session
        .convert_units(&[0], &[0], ConversionType::FromInches, &[])
        .unwrap();
    let volumes = session.project().objects()[0].volumes();
    let (min, max) = {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for vertex in volumes[0].mesh().vertices() {
            for axis in 0..3 {
                let value = [vertex.x, vertex.y, vertex.z][axis];
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
        (min, max)
    };
    assert_close(min, before[0].0.map(|value| value * 25.4));
    assert_close(max, before[0].1.map(|value| value * 25.4));
    let sibling = volumes[1].mesh();
    let mut sibling_min = [f64::INFINITY; 3];
    let mut sibling_max = [f64::NEG_INFINITY; 3];
    for vertex in sibling.vertices() {
        for axis in 0..3 {
            let value = [vertex.x, vertex.y, vertex.z][axis];
            sibling_min[axis] = sibling_min[axis].min(value);
            sibling_max[axis] = sibling_max[axis].max(value);
        }
    }
    assert_close(sibling_min, before[1].0);
    assert_close(sibling_max, before[1].1);
    assert_eq!(volumes[0].converted_from(), Some(StlUnit::Inches));
    assert_eq!(volumes[1].converted_from(), None);
}

const THREE_OBJECTS: &[u8] =
    include_bytes!("../../../tests/parity/object-menu-commands/three-objects.3mf");
const CONVERT_BRIM_PARTS: &[u8] =
    include_bytes!("../../../tests/parity/object-menu-commands/convert-brim-parts.3mf");

fn object_names(session: &PlaterSession) -> Vec<String> {
    session
        .project()
        .objects()
        .iter()
        .map(|object| object.name().to_owned())
        .collect()
}

/// Native window 2.5.5: `Plater::convert_unit` (`Plater.cpp:19499-19529`) removes the converted
/// objects and `load_model_objects` appends them at the end; one selected object A moves behind
/// B and C, selected A and B move behind C in their original order.
#[test]
fn convert_units_moves_converted_objects_to_the_end_of_the_list() {
    let mut session = PlaterSession::load(THREE_OBJECTS.to_vec()).unwrap();
    assert_eq!(object_names(&session), ["A", "B", "C"]);
    assert!(
        session
            .convert_units(&[0], &[], ConversionType::FromInches, &[])
            .unwrap()
    );
    assert_eq!(object_names(&session), ["B", "C", "A"]);

    let mut session = PlaterSession::load(THREE_OBJECTS.to_vec()).unwrap();
    assert!(
        session
            .convert_units(&[0, 1], &[], ConversionType::FromInches, &[])
            .unwrap()
    );
    assert_eq!(object_names(&session), ["C", "A", "B"]);
}

/// `ModelObject::convert_units` (`Model.cpp:2013-2077`): every non-empty volume of the new object
/// gets the source indices, also the sibling part that was not converted; the brim ears are cleared.
#[test]
fn converting_one_part_writes_both_source_indices_and_clears_the_brim_ears() {
    let mut session = PlaterSession::load(CONVERT_BRIM_PARTS.to_vec()).unwrap();
    assert_eq!(session.project().objects()[0].brim_points().len(), 1);
    assert!(
        session
            .convert_units(&[0], &[1], ConversionType::FromInches, &[])
            .unwrap()
    );
    let object = &session.project().objects()[0];
    assert!(object.brim_points().is_empty());
    let saved = session.save_project(&Default::default()).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut xml = String::new();
    use std::io::Read;
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert_eq!(
        xml.matches("key=\"source_object_id\" value=\"0\"").count(),
        2,
        "{xml}"
    );
    assert!(xml.contains("key=\"source_volume_id\" value=\"0\""));
    assert!(xml.contains("key=\"source_volume_id\" value=\"1\""));
}

const PRISM: &[u8] = include_bytes!("../../../tests/parity/planar-cut/cut-prism.3mf");

/// `Plater::load_model_objects` (`Plater.cpp:10380-10413`): a 10 mm part converted from meters
/// is 10 m; the question appears, No keeps it 1000x, Yes scales the instance to the bed.
#[test]
fn convert_from_meters_asks_object_too_large_and_yes_fits_the_bed() {
    let session = PlaterSession::load(PRISM.to_vec()).unwrap();
    let questions = session
        .convert_unit_questions(&[0], &[], ConversionType::FromMeters)
        .unwrap();
    assert_eq!(questions.len(), 1);
    assert!(!questions[0].scale_mesh);
    let ratio = questions[0].ratio;
    assert!(ratio > 10.0 && ratio < 10000.0, "{ratio}");

    let mut session = PlaterSession::load(PRISM.to_vec()).unwrap();
    assert!(
        session
            .convert_units(&[0], &[], ConversionType::FromMeters, &[false])
            .unwrap()
    );
    let transform = session.instance_transform(0, 0).unwrap().to_column_major();
    assert!((transform[0] - 1.0).abs() < 1e-9, "{}", transform[0]);

    let mut session = PlaterSession::load(PRISM.to_vec()).unwrap();
    assert!(
        session
            .convert_units(&[0], &[], ConversionType::FromMeters, &[true])
            .unwrap()
    );
    let transform = session.instance_transform(0, 0).unwrap().to_column_major();
    assert!(
        (transform[0] - 1.0 / ratio).abs() < 1e-5,
        "{} vs {}",
        transform[0],
        1.0 / ratio
    );
}

const CONVERT_MATRIX_TWO_PARTS: &[u8] =
    include_bytes!("../../../tests/parity/object-menu-commands/convert-matrix-two-parts.3mf");

fn assert_pure_translation(
    session: &PlaterSession,
    object: usize,
    volume: usize,
    expected: [f64; 3],
) {
    let matrix = session.project().objects()[object].volumes()[volume]
        .transform()
        .to_column_major();
    let identity = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    for (index, &value) in identity.iter().enumerate() {
        assert!(
            (matrix[index] - value).abs() < 1e-5,
            "matrix[{index}] = {} for {expected:?}",
            matrix[index]
        );
    }
    assert_close([matrix[12], matrix[13], matrix[14]], expected);
}

fn mesh_bounds(session: &PlaterSession, object: usize, volume: usize) -> ([f64; 3], [f64; 3]) {
    let mesh = session.project().objects()[object].volumes()[volume].mesh();
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in mesh.vertices() {
        let values = [vertex.x, vertex.y, vertex.z];
        for axis in 0..3 {
            min[axis] = min[axis].min(values[axis]);
            max[axis] = max[axis].max(values[axis]);
        }
    }
    (min, max)
}

/// Native window 2.5.5 on convert-matrix-two-parts.3mf (component transforms: part 1 rotated 30 deg
/// about Z and scaled 1.5 in X, part 2 mirrored in X): `ModelObject::convert_units` builds new
/// volumes with `add_volume(mesh)` (identity transform, centered mesh) and sets only the offset.
/// Object conversion saved matrices: part 1 translation [254, 254, 127], part 2 [50.8, 76.2, 101.6].
#[test]
fn convert_units_replaces_every_volume_matrix_with_a_pure_translation() {
    let mut session = PlaterSession::load(CONVERT_MATRIX_TWO_PARTS.to_vec()).unwrap();
    assert!(
        session
            .convert_units(&[0], &[0], ConversionType::FromInches, &[])
            .unwrap()
    );
    assert_pure_translation(&session, 0, 0, [254.0, 254.0, 127.0]);
    assert_pure_translation(&session, 0, 1, [2.0, 3.0, 4.0]);
    assert_close(mesh_bounds(&session, 0, 0).0, [-10.16, -10.16, -10.16]);
    assert_close(mesh_bounds(&session, 0, 0).1, [10.16, 10.16, 10.16]);
    assert_close(mesh_bounds(&session, 0, 1).0, [-0.4, -0.4, -0.4]);
    assert_close(mesh_bounds(&session, 0, 1).1, [0.4, 0.4, 0.4]);

    let mut session = PlaterSession::load(CONVERT_MATRIX_TWO_PARTS.to_vec()).unwrap();
    assert!(
        session
            .convert_units(&[0], &[], ConversionType::FromInches, &[])
            .unwrap()
    );
    assert_pure_translation(&session, 0, 0, [254.0, 254.0, 127.0]);
    assert_pure_translation(&session, 0, 1, [50.8, 76.2, 101.6]);
    assert_close(mesh_bounds(&session, 0, 1).1, [10.16, 10.16, 10.16]);
}
