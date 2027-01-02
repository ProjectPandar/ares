use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, GenerationMetadata, PlatePictureSet, PlatePictures, PlaterSession,
    PlaterSlice, SlicerContext, ThumbnailData, WindowSliceSnapshot, slice_plater_plate,
};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const PROJECT: &[u8] = include_bytes!("../../../tests/parity/seam-paint/x1c-plain.3mf");

const AUXILIARIES: [(&str, &[u8]); 2] = [
    ("Auxiliaries/notes.txt", b"top-auxiliary-752\n"),
    ("Auxiliaries/Others/readme.txt", b"nested-auxiliary-752\n"),
];

// Member order of the real 2.5.5 window's "Export plate sliced file" for
// tests/parity/seam-paint/x1c-plain.3mf with AUXILIARIES appended:
//   GUI_PROBE_DISPLAY=:229 ~/ares-evidence/w35/todo752/gui-probe-752 --orca 2.5.5 \
//     --project ~/ares-evidence/w35/todo752/two-auxiliaries-x1c.3mf \
//     --steps ~/ares-evidence/w35/todo752/steps-probe4.json --run-id probe5 --timeout 400
// saved as ~/ares-evidence/w35/todo752/runs/probe5/work/window-sliced.gcode.3mf.3mf.
const WINDOW_MEMBERS: [&str; 18] = [
    "[Content_Types].xml",
    "Metadata/plate_1.png",
    "Metadata/plate_1_small.png",
    "Metadata/plate_no_light_1.png",
    "Metadata/top_1.png",
    "Metadata/pick_1.png",
    "Metadata/plate_1.json",
    "3D/3dmodel.model",
    "Metadata/project_settings.config",
    "Metadata/plate_1.gcode.md5",
    "Metadata/plate_1.gcode",
    "Metadata/_rels/model_settings.config.rels",
    "Metadata/model_settings.config",
    "Metadata/slice_info.config",
    "Metadata/filament_sequence.json",
    "Auxiliaries/notes.txt",
    "Auxiliaries/Others/readme.txt",
    "_rels/.rels",
];

fn with_auxiliaries() -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    for (name, bytes) in AUXILIARIES {
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn image(seed: u8) -> ThumbnailData {
    let mut pixels = Vec::with_capacity(512 * 512 * 4);
    for y in 0..512u32 {
        for x in 0..512u32 {
            pixels.extend([
                (x + u32::from(seed)) as u8,
                (y + u32::from(seed) * 3) as u8,
                ((x ^ y) + u32::from(seed) * 7) as u8,
                200,
            ]);
        }
    }
    ThumbnailData::new(512, 512, pixels).unwrap()
}

fn pictures() -> PlatePictures {
    PlatePictures {
        plates: vec![PlatePictureSet {
            plate: 1,
            primary: image(0),
            no_light: image(1),
            top: image(2),
            pick: image(3),
        }],
    }
}

fn members(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            let mut body = Vec::new();
            entry.read_to_end(&mut body).unwrap();
            (entry.name().to_owned(), body)
        })
        .collect()
}

#[tokio::test]
async fn window_sliced_export_keeps_project_auxiliaries_like_window() {
    let mut session = PlaterSession::load(with_auxiliaries()).unwrap();
    let overrides = ConfigOverrides::default();
    let mut output = slice_plater_plate(
        &mut session,
        PlaterSlice {
            plate: Some(1),
            overrides: &overrides,
            validate_print: false,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let snapshot = WindowSliceSnapshot::take_from(&mut output).expect("slice archive");
    session.store_window_slice(1, snapshot);
    let bytes = session
        .export_gcode_3mf_with_pictures(
            &overrides,
            vec![(1, b"; plate 1\n".to_vec())],
            Some(&pictures()),
        )
        .unwrap();
    let members = members(&bytes);
    let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, WINDOW_MEMBERS);
    for (name, expected) in AUXILIARIES {
        let found = members
            .iter()
            .find(|(candidate, _)| candidate == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(found.1, expected, "{name}");
    }
}
