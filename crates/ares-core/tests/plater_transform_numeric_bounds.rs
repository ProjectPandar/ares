//! Numeric boundary validation for PlaterSession transforms, scale/size edits,
//! and flat-mesh scaling (`GizmoObjectManipulation.cpp:317-490`,
//! `Selection.cpp:1445-1719`).

use std::io::{Cursor, Read, Write};

use ares_core::{CoordinateType, PlaterSession, PositionEdit, ScaleEdit, SliceError};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const SINGLE: &[u8] = include_bytes!("../../../tests/parity/orca_cli_ender3.3mf");

fn is_finite_transform(session: &PlaterSession, object: usize, instance: usize) -> bool {
    session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major()
        .into_iter()
        .all(f64::is_finite)
}

fn flat_sheet_project() -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(SINGLE)).unwrap();
    let mut out = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(&mut out);
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let options = SimpleFileOptions::default().compression_method(entry.compression());
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        writer.start_file(&name, options).unwrap();
        if name.starts_with("3D/Objects/")
            && name.ends_with(".model")
            && let Ok(text) = std::str::from_utf8(&bytes)
            && let Some(start) = text.find("<mesh>")
            && let Some(end) = text.find("</mesh>")
        {
            let sheet = concat!(
                "<mesh><vertices>",
                r#"<vertex x="-5" y="-5" z="0"/>"#,
                r#"<vertex x="5" y="-5" z="0"/>"#,
                r#"<vertex x="5" y="5" z="0"/>"#,
                r#"<vertex x="-5" y="5" z="0"/>"#,
                "</vertices><triangles>",
                r#"<triangle v1="0" v2="1" v3="2"/>"#,
                r#"<triangle v1="0" v2="2" v3="3"/>"#,
                "</triangles></mesh>",
            );
            let replaced = format!(
                "{}{}{}",
                &text[..start],
                sheet,
                &text[end + "</mesh>".len()..]
            );
            writer.write_all(replaced.as_bytes()).unwrap();
        } else {
            writer.write_all(&bytes).unwrap();
        }
    }
    writer.finish().unwrap();
    out.into_inner()
}

#[test]
fn scale_instance_rejects_zero_and_non_finite_factors() {
    let mut session = PlaterSession::load(SINGLE.to_vec()).unwrap();
    for bad in [
        [0.0, 1.0, 1.0],
        [1.0, f64::NAN, 1.0],
        [1.0, 1.0, f64::INFINITY],
        [f64::NEG_INFINITY, 1.0, 1.0],
    ] {
        assert!(
            matches!(
                session.scale_instance(0, 0, bad),
                Err(SliceError::InvalidInput(_))
            ),
            "world scale_instance must reject {bad:?}"
        );
        assert!(
            matches!(
                session.scale_instance_in(0, 0, bad, CoordinateType::Object),
                Err(SliceError::InvalidInput(_))
            ),
            "object scale_instance_in must reject {bad:?}"
        );
    }
    // Subsequent Object-space scaling must remain invertible and never panic.
    session
        .scale_instance_in(0, 0, [1.5, 1.0, 1.0], CoordinateType::Object)
        .unwrap();
    assert!(is_finite_transform(&session, 0, 0));
}

#[test]
fn set_scale_and_set_size_reject_non_finite_values() {
    let mut session = PlaterSession::load(SINGLE.to_vec()).unwrap();
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let edit = ScaleEdit {
            axis: 0,
            value,
            uniform: false,
        };
        assert!(matches!(
            session.set_scale(0, 0, edit, CoordinateType::World),
            Err(SliceError::InvalidInput(_))
        ));
        assert!(matches!(
            session.set_size(0, 0, edit, CoordinateType::World),
            Err(SliceError::InvalidInput(_))
        ));
        assert!(matches!(
            session.set_scale(0, 0, edit, CoordinateType::Object),
            Err(SliceError::InvalidInput(_))
        ));
        assert!(matches!(
            session.set_size(0, 0, edit, CoordinateType::Object),
            Err(SliceError::InvalidInput(_))
        ));
    }
    assert!(is_finite_transform(&session, 0, 0));
}

#[test]
fn set_size_and_scale_on_flat_sheet_preserve_finite_transform() {
    let mut session = PlaterSession::load(flat_sheet_project()).unwrap();
    let (scale, size) = session.scale_and_size(0, 0, CoordinateType::World).unwrap();
    assert!(scale.into_iter().all(f64::is_finite), "scale={scale:?}");
    assert_eq!(size[2], 0.0);

    session
        .set_size(
            0,
            0,
            ScaleEdit {
                axis: 0,
                value: size[0] * 1.5,
                uniform: false,
            },
            CoordinateType::World,
        )
        .unwrap();
    assert!(is_finite_transform(&session, 0, 0));

    // Setting size on the zero-thickness axis itself must stay finite.
    session
        .set_size(
            0,
            0,
            ScaleEdit {
                axis: 2,
                value: 5.0,
                uniform: false,
            },
            CoordinateType::Object,
        )
        .unwrap();
    assert!(is_finite_transform(&session, 0, 0));
}

#[test]
fn translate_rotate_position_and_lay_on_face_reject_non_finite_or_zero_inputs() {
    let mut session = PlaterSession::load(SINGLE.to_vec()).unwrap();
    assert!(matches!(
        session.translate_instance(0, 0, [f64::NAN, 0.0, 0.0]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.rotate_instance(0, 0, [0.0, f64::INFINITY, 0.0]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.set_absolute_rotation(0, 0, 0, f64::NAN),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 0,
                value: f64::INFINITY,
            },
            CoordinateType::World,
        ),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.lay_on_face(0, 0, [0.0, 0.0, 0.0]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.lay_on_face(0, 0, [f64::NAN, 0.0, 1.0]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(is_finite_transform(&session, 0, 0));
}
