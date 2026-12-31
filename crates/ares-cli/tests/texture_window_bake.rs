use ares_core::{ConfigOverrides, PlaterSession};
use serde_json::Value;
use std::io::Read;

const FIXTURES: &[(&str, &[u8], &[u8])] = &[
    (
        "one-part",
        include_bytes!(
            "../../../tests/parity/saved-texture-displacement/window-bake/one-part-input.3mf"
        ),
        include_bytes!(
            "../../../tests/parity/saved-texture-displacement/window-bake/one-part-window.3mf"
        ),
    ),
    (
        "two-parts",
        include_bytes!(
            "../../../tests/parity/saved-texture-displacement/window-bake/two-parts-input.3mf"
        ),
        include_bytes!(
            "../../../tests/parity/saved-texture-displacement/window-bake/two-parts-window.3mf"
        ),
    ),
    (
        "new-mixed-filaments",
        include_bytes!(
            "../../../tests/parity/saved-texture-displacement/window-bake/new-mixed-filaments-input.3mf"
        ),
        include_bytes!(
            "../../../tests/parity/saved-texture-displacement/window-bake/new-mixed-filaments-window.3mf"
        ),
    ),
];

fn members(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = std::collections::BTreeMap::new();
    for index in 0..zip.len() {
        let mut file = zip.by_index(index).unwrap();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        out.insert(file.name().to_owned(), data);
    }
    out
}

fn texture_json(files: &std::collections::BTreeMap<String, Vec<u8>>) -> Value {
    let name = files
        .keys()
        .find(|name| name.starts_with("Metadata/texture_displacement/") && name.ends_with(".json"))
        .unwrap();
    let mut value: Value = serde_json::from_slice(&files[name]).unwrap();
    let layer = value["layers"][0].as_object_mut().unwrap();
    layer.insert("path_in_3mf".into(), Value::String("<png>".into()));
    value
}

fn check_filament_config(window: &Value, session: &Value, case: &str) {
    let a = window;
    let b = session;
    let keys = [
        "filament_colour",
        "filament_multi_colour",
        "filament_colour_type",
        "filament_is_mixed",
        "filament_mixed_components",
        "filament_mixed_gradient",
        "filament_mixed_gradient_curve",
        "filament_mixed_gradient_per_part",
        "filament_mixed_gradient_range",
        "filament_mixed_sublayer_ratios",
    ];
    for key in keys {
        assert_eq!(a[key], b[key], "{case}: {key}");
    }
    if case == "new-mixed-filaments" {
        assert_eq!(a["filament_colour"].as_array().unwrap().len(), 12);
        assert_eq!(
            a["filament_colour"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|value| value.as_str().is_some())
                .count(),
            12
        );
        assert_eq!(
            a["filament_is_mixed"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|value| value.as_str() == Some("1"))
                .count(),
            8
        );
    }
}

#[test]
fn baked_window_fixtures_match_session() {
    for &(case, input, window) in FIXTURES {
        let mut session = PlaterSession::load(input.to_vec()).unwrap();
        let object = session.project().objects()[0].id();
        let outcome = session.bake_texture_displacement(object, None).unwrap();
        assert_eq!(outcome.undo_name, "Bake texture displacement", "{case}");
        let expected_parts = if case == "two-parts" { 2 } else { 1 };
        assert_eq!(outcome.committed_parts, expected_parts, "{case}");
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();

        let window = members(window);
        let session = members(&saved);
        for name in window
            .keys()
            .filter(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
        {
            assert_eq!(
                window[name], session[name],
                "{case}: mesh object file {name} differs"
            );
        }
        let window_json = texture_json(&window);
        let session_json = texture_json(&session);
        assert_eq!(
            window_json, session_json,
            "{case}: texture layers/options differ"
        );
        let window_png = window
            .iter()
            .find(|(name, _)| {
                name.starts_with("Metadata/texture_displacement/") && name.ends_with(".png")
            })
            .unwrap();
        let session_png = session
            .iter()
            .find(|(name, _)| {
                name.starts_with("Metadata/texture_displacement/") && name.ends_with(".png")
            })
            .unwrap();
        assert_eq!(window_png.1, session_png.1, "{case}: texture PNG differs");
        let window_config: Value =
            serde_json::from_slice(&window["Metadata/project_settings.config"]).unwrap();
        let session_config: Value =
            serde_json::from_slice(&session["Metadata/project_settings.config"]).unwrap();
        check_filament_config(&window_config, &session_config, case);
    }
}
