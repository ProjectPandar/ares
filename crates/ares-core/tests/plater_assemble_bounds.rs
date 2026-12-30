//! `center_around_origin(true)` uses all volumes for the center while `ensure_on_bed`
//! uses model parts only for the z shift (`Model.cpp:1883-1921`).

use ares_core::{
    ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice, SlicerContext,
    slice_plater_plate,
};

const MODIFIER_BOUNDS: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/assemble-modifier-bounds.3mf");
const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/align-front-two-objects.3mf");

fn offset(session: &PlaterSession) -> [f64; 3] {
    let matrix = session.instance_transform(0, 0).unwrap().to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

#[test]
fn assembly_centers_on_all_volumes_but_grounds_on_model_parts_only() {
    // World boxes after the build item z=20:
    // part A x 118..138, y 118..138, z 20..30;
    // modifier A x 105..145, y 118..138, z 12.5..32.5;
    // part B x 45..55, y 5..15, z 20..30.
    // full_raw_mesh_bounding_box center = (95, 71.5, 22.5); model-part min z = 20.
    // center_around_origin(true) -> shift -(95, 71.5, 22.5); ensure_on_bed shifts z -20;
    // the instance ends at (95, 71.5, 22.5 - 20 = 2.5).
    let mut session = PlaterSession::load(MODIFIER_BOUNDS.to_vec()).unwrap();
    session.assemble(&[0, 1], &[]).unwrap();
    assert_eq!(offset(&session), [95.0, 71.5, 2.5]);

    // The window 3MF load grounds the auto-drop objects; with Auto Drop off
    // assemble keeps the same center.
    let mut floating = PlaterSession::load(MODIFIER_BOUNDS.to_vec()).unwrap();
    floating.set_auto_drop(&[0, 1], false).unwrap();
    floating.assemble(&[0, 1], &[]).unwrap();
    assert_eq!(offset(&floating), [95.0, 71.5, 2.5]);
}

fn slice_live(session: &mut PlaterSession) -> Vec<u8> {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(slice_plater_plate(
            session,
            PlaterSlice {
                plate: Some(1),
                overrides: &ConfigOverrides::default(),
                validate_print: true,
            },
            GenerationMetadata::default(),
            SlicerContext::new(0),
        ))
        .expect("live assembled session should slice cleanly")
        .gcode
}

#[test]
fn assembled_two_objects_slice_live_identical_to_saved_project() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    session.assemble(&[0, 1], &[]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reloaded = PlaterSession::load(saved).unwrap();
    assert_eq!(
        slice_live(&mut session),
        slice_live(&mut reloaded),
        "live assemble slice must preserve member offsets like the saved project"
    );
}

#[test]
fn assembled_scaled_member_slices_live_identical_to_saved_project() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    session.scale_instance(1, 0, [1.5, 2.0, 1.0]).unwrap();
    session.assemble(&[0, 1], &[]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reloaded = PlaterSession::load(saved).unwrap();
    assert_eq!(
        slice_live(&mut session),
        slice_live(&mut reloaded),
        "live assemble slice must preserve member scale and offsets like the saved project"
    );
}
