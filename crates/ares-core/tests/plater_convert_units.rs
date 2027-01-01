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
            .convert_units(&[0], &[], ConversionType::FromInches)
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
        .convert_units(&[0], &[], ConversionType::FromInches)
        .unwrap();
    assert!(
        session
            .convert_units(&[0], &[], ConversionType::ToInches)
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
            .convert_units(&[0], &[], ConversionType::FromMeters)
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
            .convert_units(&[0], &[], ConversionType::ToMeters)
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
        .convert_units(&[0], &[0], ConversionType::FromInches)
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
