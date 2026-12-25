//! `docs/architecture/2026-12-25-kept-object-settings.md`: the settings of a loaded object and its parts
//! in the saved file, after an edit replaced the object by others.

use ares_core::{ArrangeSettings, Clipboard, CutDowel, CutDowelShape, PlaterSession};

use super::plater_settings_clipboard::{Settings, project, saved, settings};

const OBJECT: &[(&str, &str)] = &[
    ("extruder", "1"),
    ("wall_loops", "4"),
    ("brim_type", "outer_only"),
];
const SOLID: &[(&str, &str)] = &[("top_shell_layers", "7")];
const MODIFIER: &[(&str, &str)] = &[("sparse_infill_density", "60%")];

fn load() -> PlaterSession {
    project(OBJECT, [SOLID, MODIFIER], &[])
}

fn source() -> Vec<Settings> {
    vec![settings(OBJECT), settings(SOLID), settings(MODIFIER)]
}

#[test]
fn both_halves_of_a_cut_keep_the_settings() {
    let mut session = load();
    session.cut((0, 0), 5.0, [true, true]).unwrap();
    assert_eq!(saved(&session), [source(), source()]);

    let mut session = load();
    session.cut((0, 0), 5.0, [false, true]).unwrap();
    assert_eq!(saved(&session), [source()]);
}

/// Removing the modifier has put the settings of the solid on the object (`GUI_ObjectList.cpp:3035`).
#[test]
fn the_halves_and_the_dowel_of_a_cut_keep_the_settings() {
    let mut session = load();
    session.remove_parts(&[(0, 0, 1)]).unwrap();
    let dowel = CutDowel {
        center: [80.0, 50.0],
        radius: 1.5,
        depth_per_side: 1.5,
        radius_tolerance: 0.1,
        height_tolerance: 0.1,
        shape: CutDowelShape::Square,
        z_angle: 0.0,
    };
    session.cut_with_dowel((0, 0), 5.0, dowel).unwrap();
    let object = settings(&[OBJECT, SOLID].concat());
    let half = vec![object.clone(), Settings::new(), Settings::new()];
    let pin = vec![object, Settings::new()];
    assert_eq!(saved(&session), [half.clone(), half, pin]);
}

#[test]
fn copies_that_fill_the_bed_keep_the_settings() {
    let mut session = load();
    let arrange = ArrangeSettings {
        distance: 0.0,
        enable_rotation: false,
        allow_multi_materials_on_same_plate: true,
        avoid_extrusion_cali_region: false,
        align_to_y_axis: false,
    };
    let added = session.fill_bed_with_copies((0, 0), arrange).unwrap();
    assert!(added > 0);
    assert_eq!(saved(&session), vec![source(); added + 1]);
}

/// `ModelObject::split` sets the settings of the part on the object (`Model.cpp:2299-2300`, `:2323`).
#[test]
fn split_objects_keep_the_settings() {
    let mut session = load();
    session.remove_parts(&[(0, 0, 1)]).unwrap();
    session.split_to_objects(0, false).unwrap();
    let object = [OBJECT, SOLID].concat();
    assert_eq!(
        saved(&session),
        vec![vec![settings(&object), Settings::new()]; 3]
    );
}

/// Each new part gets the filament of its source too (`Model.cpp:3018`).
#[test]
fn split_parts_keep_the_settings() {
    let mut session = load();
    session.split_to_parts(0, 0).unwrap();
    let solid = settings(&[&[("extruder", "1")][..], SOLID].concat());
    assert_eq!(
        saved(&session),
        [[
            settings(OBJECT),
            solid.clone(),
            solid.clone(),
            solid,
            settings(MODIFIER)
        ]]
    );
}

/// Each part gets the filament of its object.
#[test]
fn an_assembly_keeps_the_settings() {
    let mut session = load();
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    session.assemble(&[0, 1], &[(0, 0), (1, 0)]).unwrap();
    let part = |own: &[(&str, &str)]| settings(&[&[("extruder", "1")][..], own].concat());
    assert_eq!(
        saved(&session),
        [[
            settings(OBJECT),
            part(SOLID),
            part(SOLID),
            part(MODIFIER),
            part(MODIFIER)
        ]]
    );
}
