use std::{env, fs::File, io::Read, path::PathBuf};

use ares_core::{generate_adaptive_layer_height_profile, load_project};
use zip::ZipArchive;

const DOME: &[u8] = include_bytes!("../../../tests/parity/object-layer-profiles/dome.3mf");

#[test]
fn adaptive_dome_profiles_match_orcaslicer_gui_at_both_qualities() {
    let Some(saves) = env::var_os("ARES_ADAPTIVE_LAYER_GUI_SAVES").map(PathBuf::from) else {
        eprintln!("SKIPPED: OrcaSlicer GUI saves unavailable (ARES_ADAPTIVE_LAYER_GUI_SAVES)");
        return;
    };
    let project = load_project(DOME).unwrap();

    for (quality, name) in [(0.50, "dome-q050.3mf"), (0.14, "dome-q014.3mf")] {
        let path = saves.join(name);
        let file = File::open(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        let mut archive = ZipArchive::new(file).unwrap();
        let mut saved = String::new();
        archive
            .by_name("Metadata/layer_heights_profile.txt")
            .unwrap()
            .read_to_string(&mut saved)
            .unwrap();
        let fields: Vec<_> = saved
            .trim_end()
            .strip_prefix("object_id=1|")
            .unwrap()
            .split(';')
            .collect();
        let profile = generate_adaptive_layer_height_profile(&project, 0, quality).unwrap();
        let (expected, expected_remainder) = fields.as_chunks::<2>();
        let (actual, actual_remainder) = profile.as_chunks::<2>();
        assert!(expected_remainder.is_empty() && actual_remainder.is_empty());
        assert_eq!(actual.len(), expected.len(), "{name} knot count");

        // bbs_3mf.cpp:7962 writes each profile field with %f.
        for (index, (&[z, height], &[saved_z, saved_height])) in
            actual.iter().zip(expected).enumerate()
        {
            assert_eq!(format!("{z:.6}"), saved_z, "{name} knot {index} Z");
            assert_eq!(
                format!("{height:.6}"),
                saved_height,
                "{name} knot {index} height"
            );
        }
    }
}
