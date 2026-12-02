use std::io::{Cursor, Write};

use ares_core::{LayerHeightProfileEdit, PlaterSession};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const DOME: &[u8] = include_bytes!("../../../tests/parity/object-layer-profiles/dome.3mf");

fn dome_with_profile(profile: &str) -> PlaterSession {
    let mut fixture = ZipArchive::new(Cursor::new(DOME)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..fixture.len() {
        archive
            .raw_copy_file(fixture.by_index(index).unwrap())
            .unwrap();
    }
    archive
        .start_file(
            "Metadata/layer_heights_profile.txt",
            SimpleFileOptions::default(),
        )
        .unwrap();
    writeln!(archive, "object_id=1|{profile}").unwrap();
    PlaterSession::load(archive.finish().unwrap().into_inner()).unwrap()
}

fn open_editor(session: &mut PlaterSession) {
    session
        .edit_layer_height_profile(0, LayerHeightProfileEdit::BrushStart, &Default::default())
        .unwrap();
}

#[test]
fn the_editor_reports_generated_and_saved_fixed_profiles_as_fixed() {
    let mut generated = PlaterSession::load(DOME.to_vec()).unwrap();
    open_editor(&mut generated);
    assert_eq!(generated.layer_height_brush_is_fixed(), Some(true));

    let mut saved = dome_with_profile("0;0.3;0.3;0.30001;0.3;0.2;6;0.20001");
    open_editor(&mut saved);
    assert_eq!(saved.layer_height_brush_is_fixed(), Some(true));
}

#[test]
fn non_nominal_thickness_or_extra_knots_leave_reset_available() {
    for profile in [
        "0;0.3;0.3;0.3;0.3;0.25;6;0.25",
        "0;0.3;0.3;0.3;0.31;0.2;6;0.2",
        "0;0.3;0.3;0.3;0.3;0.2;0.5;0.2;6;0.2",
        "0;0.3;0.5;0.3;0.5;0.2;6;0.2",
    ] {
        let mut session = dome_with_profile(profile);
        open_editor(&mut session);
        assert_eq!(
            session.layer_height_brush_is_fixed(),
            Some(false),
            "{profile}"
        );
    }
}

#[test]
fn a_short_object_with_no_second_layer_midpoint_is_fixed() {
    let mut session = dome_with_profile("0;0.3;0.3;0.3;0.3;0.25;0.36;0.25");
    session.scale_instance(0, 0, [1.0, 1.0, 0.06]).unwrap();
    open_editor(&mut session);
    assert_eq!(session.layer_height_brush_is_fixed(), Some(true));
}
