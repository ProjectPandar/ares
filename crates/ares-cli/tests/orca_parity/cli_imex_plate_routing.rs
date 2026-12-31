use std::io::{Cursor, Read};

use ares_core::{
    ConfigOverrides, GenerationMetadata, PlatePictureSet, PlatePictures, PlaterSession,
    PlaterSlice, SlicerContext, ThumbnailData,
};
use zip::ZipArchive;

use super::slice_pair;

#[path = "cli_imex_plate_routing/firmware_frame.rs"]
mod firmware_frame;

#[path = "cli_imex_plate_routing/heaters.rs"]
mod heaters;

#[path = "cli_imex_plate_routing/startup.rs"]
mod startup;

#[path = "cli_imex_plate_routing/validation.rs"]
mod validation;

#[path = "cli_imex_plate_routing/whole_file.rs"]
mod whole_file;

const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/imex-plate-routing"
);

fn assert_copy_mode(case: &str) {
    let input = std::fs::read(format!("{FIXTURES}/{case}.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair(case, &input, 0) else {
        return;
    };
    for gcode in [native.unwrap(), ares.unwrap()] {
        let modes: Vec<_> = gcode
            .lines()
            .filter(|line| line.starts_with("SET_PRINT_MODE "))
            .collect();
        assert_eq!(modes, ["SET_PRINT_MODE MODE=COPY"]);
    }
}

#[test]
fn absent_plate_mode_uses_the_process_mode() {
    assert_copy_mode("process-copy");
}

#[test]
fn selected_plate_mode_overrides_the_process_mode() {
    assert_copy_mode("plate-copy");
}

#[test]
fn selected_plate_head_map_round_trips_through_startup_template() {
    let input = std::fs::read(format!("{FIXTURES}/head-filament-map.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair("head-filament-map", &input, 0) else {
        return;
    };
    for gcode in [native.unwrap(), ares.unwrap()] {
        assert!(gcode.lines().any(|line| line == "; selected-head-map=1:1"));
    }
}

fn routing_commands(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .map(|line| line.split(';').next().unwrap().trim())
        .filter(|line| matches!(*line, "T0" | "T1") || line.starts_with("SET_PRESSURE_ADVANCE "))
        .collect()
}

#[test]
fn idex_primary_selects_both_model_tools_with_unqualified_pressure_advance() {
    let input = std::fs::read(format!("{FIXTURES}/idex-two-colours.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair("idex-two-colours", &input, 0) else {
        return;
    };
    let native = native.unwrap();
    let ares = ares.unwrap();
    let commands = routing_commands(&native);
    assert!(commands.contains(&"T0"));
    assert!(commands.contains(&"T1"));
    assert!(commands.contains(&"SET_PRESSURE_ADVANCE ADVANCE=0.021"));
    assert!(commands.contains(&"SET_PRESSURE_ADVANCE ADVANCE=0.036"));
    assert_eq!(routing_commands(&ares), commands);
}

fn plate_block(archive: &[u8]) -> String {
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut text = String::new();
    zip.by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    let start = text.find("<plate>").unwrap();
    let end = text[start..].find("</plate>").unwrap() + "</plate>".len();
    text[start..start + end].to_owned()
}

fn pictures(plate: u32) -> PlatePictures {
    let image = || ThumbnailData::new(512, 512, vec![0; 512 * 512 * 4]).unwrap();
    PlatePictures {
        plates: vec![PlatePictureSet {
            plate,
            primary: image(),
            no_light: image(),
            top: image(),
            pick: image(),
        }],
    }
}

fn ares_saved_plate_block(input: &[u8], mode: &str) -> String {
    let mut session = PlaterSession::load(input.to_vec()).unwrap();
    session.set_plate_imex_mode(0, mode).unwrap();
    let saved = session
        .save_project_with_pictures(&ConfigOverrides::default(), Some(&pictures(1)))
        .unwrap();
    plate_block(&saved)
}

#[test]
fn window_saved_plate_mode_metadata_matches_ares_save() {
    let primary = std::fs::read(format!("{FIXTURES}/window-primary.3mf")).unwrap();
    for (name, mode) in [("window-copy", "copy"), ("window-mirror", "mirror")] {
        let window = std::fs::read(format!("{FIXTURES}/{name}.3mf")).unwrap();
        assert_eq!(
            ares_saved_plate_block(&primary, mode),
            plate_block(&window),
            "{name}"
        );
    }
    let primary_block = plate_block(&primary);
    for name in ["window-copy", "window-mirror"] {
        let window = std::fs::read(format!("{FIXTURES}/{name}.3mf")).unwrap();
        assert_eq!(
            ares_saved_plate_block(&window, "primary"),
            primary_block,
            "{name} back to primary"
        );
    }
}

#[test]
fn window_saved_mode_cli_slice_matches_ares_session_slice_after_edit() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = std::fs::read(format!("{FIXTURES}/window-single-primary.3mf")).unwrap();
    for (name, mode) in [
        ("window-single-copy", "copy"),
        ("window-single-mirror", "mirror"),
    ] {
        let window = std::fs::read(format!("{FIXTURES}/{name}.3mf")).unwrap();
        let exported = runner
            .fixture_case(&format!("imex/{name}"), window)
            .unwrap();
        let native = runner.slice_selected_plate_case(&exported, 1).unwrap();
        let mut session = PlaterSession::load(input.clone()).unwrap();
        session.set_plate_imex_mode(0, mode).unwrap();
        let ares = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(ares_core::slice_plater_plate(
                &session,
                PlaterSlice {
                    plate: Some(1),
                    overrides: &ConfigOverrides::default(),
                    validate_print: false,
                },
                GenerationMetadata::default(),
                SlicerContext::new(0),
            ))
            .unwrap()
            .gcode;
        crate::golden::compare_ordered_bytes_generator_only(&native.reference, &ares)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
    }
}

#[test]
fn window_saved_head_map_metadata_matches_ares_save_after_edit() {
    let input = std::fs::read(format!("{FIXTURES}/window-single-primary.3mf")).unwrap();
    let window = std::fs::read(format!("{FIXTURES}/window-single-head-map.3mf")).unwrap();
    let mut session = PlaterSession::load(input).unwrap();
    session.set_plate_imex_mode(0, "copy").unwrap();
    session
        .set_plate_imex_head_filament_map(0, &std::collections::BTreeMap::from([(0, 2)]))
        .unwrap();
    let saved = session
        .save_project_with_pictures(&ConfigOverrides::default(), Some(&pictures(1)))
        .unwrap();
    let block = plate_block(&saved);
    assert!(
        block.contains(r#"key="imex_parallel_mode" value="copy""#),
        "{block}"
    );
    assert!(
        block.contains(r#"key="imex_head_filament_map" value="0:2""#),
        "{block}"
    );
    assert_eq!(block, plate_block(&window));
}

#[test]
fn window_saved_head_map_cli_slice_matches_ares_session_slice_after_edit() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let window = std::fs::read(format!("{FIXTURES}/window-single-head-map.3mf")).unwrap();
    let exported = runner
        .fixture_case("imex/window-single-head-map", window.clone())
        .unwrap();
    let native = runner.slice_selected_plate_case(&exported, 1).unwrap();
    let mut session = PlaterSession::load(window).unwrap();
    session.reset_plate_imex_head_filament_map(0).unwrap();
    session.set_plate_imex_mode(0, "copy").unwrap();
    session
        .set_plate_imex_head_filament_map(0, &std::collections::BTreeMap::from([(0, 2)]))
        .unwrap();
    let ares = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(ares_core::slice_plater_plate(
            &session,
            PlaterSlice {
                plate: Some(1),
                overrides: &ConfigOverrides::default(),
                validate_print: false,
            },
            GenerationMetadata::default(),
            SlicerContext::new(0),
        ))
        .unwrap()
        .gcode;
    crate::golden::compare_ordered_bytes_generator_only(&native.reference, &ares)
        .unwrap_or_else(|error| panic!("window-single-head-map: {error}"));
}
