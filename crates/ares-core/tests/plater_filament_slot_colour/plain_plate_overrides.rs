use ares_core::{
    ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice, SlicerContext,
    slice_plater_plate,
};
use serde_json::json;

use super::{colour, saved_settings, slots};

fn gcode_value(gcode: &[u8], key: &str) -> Option<String> {
    let marker = format!("; {key} = ");
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix(&marker).map(str::to_owned))
}

#[tokio::test]
async fn a_recolour_replayed_over_palette_overrides_reaches_the_plain_plater_gcode_and_saved_project()
 {
    let project = slots(&["#CF3020", "#307CC0"], |_| {});
    // The selected presets' palette before the edit, as the web sends it with every slice and save.
    let overrides = ConfigOverrides::from_json(
        br##"{"filament_colour":["#CF3020","#307CC0"],
              "filament_multi_colour":["#CF3020","#307CC0"],
              "filament_colour_type":["1","1"]}"##,
    )
    .unwrap();
    let mut session = PlaterSession::load(project).unwrap();
    session
        .edit_filament_slots(colour(2, &["#00C1AE", "#0055FF"], true))
        .unwrap();
    let sliced = slice_plater_plate(
        &mut session,
        PlaterSlice {
            plate: None,
            overrides: &overrides,
            validate_print: false,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let gcode = sliced.gcode;
    assert_eq!(
        gcode_value(&gcode, "filament_colour").as_deref(),
        Some("#CF3020;#00C1AE")
    );
    // escape_strings_cstyle (Config.cpp:113-121) quotes a value holding a space.
    assert_eq!(
        gcode_value(&gcode, "filament_multi_colour").as_deref(),
        Some(r##"#CF3020;"#00C1AE #0055FF""##)
    );
    assert_eq!(
        gcode_value(&gcode, "extruder_colour").as_deref(),
        Some("#CF3020;#00C1AE")
    );
    assert_eq!(gcode_value(&gcode, "filament_colour_type"), None);

    let saved = session.save_project(&overrides).unwrap();
    let settings = saved_settings(saved);
    assert_eq!(settings["filament_colour"], json!(["#CF3020", "#00C1AE"]));
    assert_eq!(
        settings["filament_multi_colour"],
        json!(["#CF3020", "#00C1AE #0055FF"])
    );
    assert_eq!(settings["filament_colour_type"], json!(["1", "0"]));
}
