use std::io::{Cursor, Read as _, Write as _};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::saved_multi_object::check;
use crate::OrcaRunner;

const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../tests/parity/shared-mesh-centering/plate-local.3mf");
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const FLUSH_MODE: &str = "key=\"filament_map_mode\" value=\"Auto For Flush\"";

/// A stored plate mode survives the re-export (`bbs_3mf.cpp:4674-4682`
/// reads it over the `PartPlate.cpp:264` default, `:8507-8510` writes it
/// per plate); plate 1 keeps `Auto For Flush`.
#[test]
fn unsliced_saved_export_keeps_a_manual_plate_filament_map_mode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("manual-plate-two"),
        &with_second_plate_mode("Manual"),
    );
}

fn with_second_plate_mode(mode: &str) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(TWO_PLATES)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == MODEL_SETTINGS {
            let text = String::from_utf8(bytes).unwrap();
            let (head, second) = text.rsplit_once("<plate>").unwrap();
            assert_eq!(text.matches("<plate>").count(), 2);
            assert_eq!(second.matches(FLUSH_MODE).count(), 1);
            let second = second.replace(
                FLUSH_MODE,
                &format!("key=\"filament_map_mode\" value=\"{mode}\""),
            );
            bytes = format!("{head}<plate>{second}").into_bytes();
        }
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    archive.finish().unwrap().into_inner()
}
