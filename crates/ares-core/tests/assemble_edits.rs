//! Assembly-view instance edits write the assemble frame; part edits write the shared part frame.
use ares_core::plater::{
    CoordinateType, PlaterSession, SelectionFrame, SelectionKey, SelectionMode, SelectionOperation,
};
use ares_core::{ConfigOverrides, Transform3d};

const THREE_OBJECTS: &[u8] = include_bytes!(
    "../../../tests/parity/filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf"
);
const MULTI: &[u8] = include_bytes!("../../../tests/parity/assembly-view/multi-selection.3mf");

fn archive_text(session: &PlaterSession, name: &str) -> String {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string(&mut zip.by_name(name).unwrap(), &mut text).unwrap();
    text
}

fn attr(text: &str, tag: &str, id_name: &str, id: &str, attr: &str) -> Transform3d {
    let marker = format!("<{tag} ");
    let item = text
        .split(marker.as_str())
        .skip(1)
        .find(|part| {
            part.split(id_name).nth(1).is_some_and(|v| {
                v.trim_start_matches('=')
                    .trim_start_matches('"')
                    .starts_with(id)
            })
        })
        .unwrap_or_else(|| panic!("no {tag} {id_name}={id}"));
    let value = item.split(attr).nth(1).unwrap();
    let value = value.trim_start_matches('=').trim_start_matches('"');
    let value = value.split('"').next().unwrap();
    Transform3d::parse_3mf(value).unwrap()
}

fn key(volume: usize) -> SelectionKey {
    SelectionKey {
        object: 0,
        volume,
        instance: 0,
    }
}

#[test]
fn assembly_move_writes_assemble_item_and_leaves_item() {
    let mut session = PlaterSession::load(THREE_OBJECTS.to_vec()).unwrap();
    let before_model = archive_text(&session, "3D/3dmodel.model");
    let before_item = attr(&before_model, "item", "objectid", "2", "transform");
    session
        .transform_selection(
            SelectionMode::Instance,
            &[key(0)],
            SelectionOperation::Translate {
                displacement: [5.0, 0.0, 3.0],
                coordinates: CoordinateType::World,
            },
            SelectionFrame::Assemble,
        )
        .unwrap();
    let model = archive_text(&session, "3D/3dmodel.model");
    let config = archive_text(&session, "Metadata/model_settings.config");
    let item = attr(&model, "item", "objectid", "2", "transform");
    let assemble = attr(&config, "assemble_item", "object_id", "2", "transform");
    assert_eq!(item.to_column_major(), before_item.to_column_major());
    let t = assemble.to_column_major();
    assert_eq!((t[12], t[13], t[14]), (101.5, 128.5, 3.0));
}

#[test]
fn assembly_rotate_turns_assemble_item_by_90_about_z() {
    let mut session = PlaterSession::load(THREE_OBJECTS.to_vec()).unwrap();
    let before_model = archive_text(&session, "3D/3dmodel.model");
    let before_item = attr(&before_model, "item", "objectid", "2", "transform");
    session
        .transform_selection(
            SelectionMode::Instance,
            &[key(0)],
            SelectionOperation::Rotate {
                radians: [0.0, 0.0, std::f64::consts::FRAC_PI_2],
            },
            SelectionFrame::Assemble,
        )
        .unwrap();
    let model = archive_text(&session, "3D/3dmodel.model");
    let config = archive_text(&session, "Metadata/model_settings.config");
    let item = attr(&model, "item", "objectid", "2", "transform");
    let assemble = attr(&config, "assemble_item", "object_id", "2", "transform");
    assert_eq!(item.to_column_major(), before_item.to_column_major());
    let m = assemble.to_column_major();
    assert!((m[0]).abs() < 1e-6 && (m[1] - 1.0).abs() < 1e-6);
    assert!((m[4] + 1.0).abs() < 1e-6 && (m[5]).abs() < 1e-6);
    assert!((m[10] - 1.0).abs() < 1e-6);
}

#[test]
fn part_move_changes_the_shared_part_and_undo_restores_one_step() {
    let mut session = PlaterSession::load(MULTI.to_vec()).unwrap();
    let key = SelectionKey {
        object: 4,
        volume: 0,
        instance: 0,
    };
    let snapshot = session.snapshot();
    let before_volume = session.project().objects()[4].volumes()[0].transform();
    let before_instance = session.project().objects()[4].instances()[0].transform();
    let before_assemble = session.project().objects()[4].instances()[0]
        .assemble()
        .unwrap()
        .0;
    session
        .transform_selection(
            SelectionMode::Volume,
            &[key],
            SelectionOperation::Translate {
                displacement: [0.0, 0.0, 2.0],
                coordinates: CoordinateType::World,
            },
            SelectionFrame::Assemble,
        )
        .unwrap();
    let after_volume = session.project().objects()[4].volumes()[0].transform();
    assert_ne!(
        after_volume.to_column_major(),
        before_volume.to_column_major()
    );
    let instance = &session.project().objects()[4].instances()[0];
    assert_eq!(
        instance.transform().to_column_major(),
        before_instance.to_column_major()
    );
    assert_eq!(
        instance.assemble().unwrap().0.to_column_major(),
        before_assemble.to_column_major()
    );
    session.load_snapshot(&snapshot);
    assert_eq!(
        session.project().objects()[4].volumes()[0]
            .transform()
            .to_column_major(),
        before_volume.to_column_major()
    );
}

#[test]
fn assembly_part_move_uses_the_rotated_assembly_frame() {
    let mut session = PlaterSession::load(MULTI.to_vec()).unwrap();
    let key = SelectionKey {
        object: 4,
        volume: 0,
        instance: 0,
    };
    session
        .transform_selection(
            SelectionMode::Instance,
            &[key],
            SelectionOperation::Rotate {
                radians: [0.0, 0.0, std::f64::consts::FRAC_PI_2],
            },
            SelectionFrame::Assemble,
        )
        .unwrap();
    let before = session.project().objects()[4].volumes()[0]
        .transform()
        .to_column_major();
    session
        .transform_selection(
            SelectionMode::Volume,
            &[key],
            SelectionOperation::Translate {
                displacement: [5.0, 0.0, 0.0],
                coordinates: CoordinateType::World,
            },
            SelectionFrame::Assemble,
        )
        .unwrap();
    let after = session.project().objects()[4].volumes()[0]
        .transform()
        .to_column_major();
    assert!(
        (after[12] - before[12]).abs() < 1e-6,
        "{before:?} -> {after:?}"
    );
    assert!(
        (after[13] - before[13] + 5.0).abs() < 1e-6,
        "{before:?} -> {after:?}"
    );
    assert!(
        (after[14] - before[14]).abs() < 1e-6,
        "{before:?} -> {after:?}"
    );
}

#[test]
fn assembly_part_lift_drops_the_prepare_instance() {
    let mut session = PlaterSession::load(THREE_OBJECTS.to_vec()).unwrap();
    let key = key(0);
    let before = session.project().objects()[0].instances()[0]
        .transform()
        .to_column_major();
    let before_z = before[14];
    session
        .transform_selection(
            SelectionMode::Volume,
            &[key],
            SelectionOperation::Translate {
                displacement: [0.0, 0.0, 2.0],
                coordinates: CoordinateType::World,
            },
            SelectionFrame::Assemble,
        )
        .unwrap();
    let after_z = session.project().objects()[0].instances()[0]
        .transform()
        .to_column_major()[14];
    assert!(
        (after_z - (before_z - 2.0)).abs() < 1e-6,
        "{before_z} -> {after_z}"
    );
}

#[test]
fn assembly_move_skips_displacements_up_to_the_01mm_threshold() {
    let mut session = PlaterSession::load(THREE_OBJECTS.to_vec()).unwrap();
    let before = session.project().objects()[0].instances()[0]
        .assemble()
        .unwrap()
        .0;
    session
        .transform_selection(
            SelectionMode::Instance,
            &[key(0)],
            SelectionOperation::Translate {
                displacement: [0.005, 0.0, 0.0],
                coordinates: CoordinateType::World,
            },
            SelectionFrame::Assemble,
        )
        .unwrap();
    let after = session.project().objects()[0].instances()[0]
        .assemble()
        .unwrap()
        .0;
    assert_eq!(before.to_column_major(), after.to_column_major());
}
