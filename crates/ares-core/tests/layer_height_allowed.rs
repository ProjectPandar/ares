//! `Plater::layers_height_allowed()` (`Plater.cpp:15189-15200`): the first instance's model
//! parts must reach above `SINKING_Z_THRESHOLD`.

use std::io::{Cursor, Read, Write};

use ares_core::{ConfigOverrides, LayerHeightProfileEdit, PlaterSession};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const DOME: &[u8] = include_bytes!("../../../tests/parity/object-layer-profiles/dome.3mf");

fn dome_translated(z: &str) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(DOME)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "3D/3dmodel.model" || name == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            let text = text
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 110 110 0\"",
                    &format!("transform=\"1 0 0 0 1 0 0 0 1 110 110 {z}\""),
                )
                .replace(
                    "<object id=\"2\">",
                    "<object id=\"2\"><metadata key=\"auto_drop\" value=\"0\"/>",
                )
                .replace("auto_drop=\"1\"", "auto_drop=\"0\"");
            bytes = text.into_bytes();
        }
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

#[test]
fn layer_height_allowed_tracks_the_first_instance_and_the_profile_edit_result() {
    let mut session = PlaterSession::load(DOME.to_vec()).unwrap();
    assert!(session.project().objects()[0].layer_height_allowed());
    let sunken = PlaterSession::load(dome_translated("-6.002")).unwrap();
    assert!(!sunken.project().objects()[0].layer_height_allowed());

    let adaptive = session
        .edit_layer_height_profile(
            0,
            LayerHeightProfileEdit::Adaptive { quality: 0.5 },
            &ConfigOverrides::default(),
        )
        .unwrap();
    assert!(adaptive.has_variable_layer);
    let reset = session
        .edit_layer_height_profile(
            0,
            LayerHeightProfileEdit::Reset,
            &ConfigOverrides::default(),
        )
        .unwrap();
    assert!(!reset.has_variable_layer);
}
