//! Overrides erased in the plater stay out of the saved project.

use std::io::{Cursor, Read};

use ares_core::{ConfigOverrides, FilamentTarget, PlaterSession};

fn saved_model_settings(session: &PlaterSession) -> String {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(saved)).unwrap();
    let mut settings = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut settings)
        .unwrap();
    settings
}

#[test]
fn erased_object_option_is_not_saved() {
    let fixture = include_bytes!("../../../tests/parity/saved-part-options/object.3mf");
    let mut session = PlaterSession::load(fixture.to_vec()).unwrap();
    assert!(saved_model_settings(&session).contains(r#"key="wall_loops""#));
    session.set_object_option(0, "wall_loops", None).unwrap();
    assert!(!saved_model_settings(&session).contains(r#"key="wall_loops""#));
}

/// The second part has its own extruder until the object's filament replaces it.
#[test]
fn part_filament_replaced_by_the_object_filament_is_not_saved() {
    let fixture = include_bytes!("../../../tests/parity/interface-shells/two-region-prism.3mf");
    let mut session = PlaterSession::load(fixture.to_vec()).unwrap();
    let object = FilamentTarget {
        object: session.project().objects()[0].id(),
        volume: None,
    };
    let extruders = |session: &PlaterSession| {
        saved_model_settings(session)
            .matches(r#"key="extruder""#)
            .count()
    };
    assert_eq!(extruders(&session), 2);
    session.set_filament(&[object], (2, 2)).unwrap();
    assert_eq!(extruders(&session), 1);

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reopened = PlaterSession::load(saved).unwrap();
    let object = &reopened.project().objects()[0];
    for part in object.volumes() {
        assert_eq!(part.effective_filament(object), 2);
    }
}
