use std::cell::RefCell;

use ares_core::{
    ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice, ProcessedGCode, SlicerContext,
    slice_plater_plate,
};

const X1C: &[u8] = include_bytes!("../../../tests/parity/seam-paint/x1c-plain.3mf");
const ONE_PART: &[u8] = include_bytes!("../../../tests/parity/window-export/one-part.3mf");
const KOBRA: &[u8] = include_bytes!("../../../tests/parity/validation/kobra3-centered/0.4.3mf");

async fn slice_project(
    project: &[u8],
    source_filename: &str,
    filename_format: Option<&str>,
) -> ProcessedGCode {
    let mut session = PlaterSession::load(project.to_vec()).unwrap();
    let overrides = ConfigOverrides::from_json(
        filename_format
            .map(|format| format!("{{\"filename_format\":\"{format}\"}}"))
            .unwrap_or_else(|| "{}".to_owned())
            .as_bytes(),
    )
    .unwrap();
    slice_plater_plate(
        &mut session,
        PlaterSlice {
            plate: Some(1),
            overrides: &overrides,
            validate_print: false,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0).with_source_filename(source_filename),
    )
    .await
    .unwrap()
}

async fn finished_names(
    project: &[u8],
    source_filename: &str,
    filename_format: Option<&str>,
) -> (String, String) {
    let output = slice_project(project, source_filename, filename_format).await;
    (
        output.result.finished_filename,
        output.result.finished_sliced_filename,
    )
}

#[tokio::test]
async fn finished_names_of_the_window_projects_use_their_real_statistics() {
    assert_eq!(
        finished_names(ONE_PART, "two-auxiliaries.3mf", None).await,
        (
            "two-auxiliaries_PETG_2.3g_9m59s.gcode".to_owned(),
            "two-auxiliaries_PETG_2.3g_9m59s.gcode.3mf".to_owned()
        )
    );
    assert_eq!(
        finished_names(KOBRA, "kobra-0.4.3mf", None).await,
        (
            "kobra-0.4_PLA_0.16_6m58s.gcode".to_owned(),
            "kobra-0.4_PLA_0.16_6m58s.gcode.3mf".to_owned()
        )
    );
}

#[tokio::test]
async fn command_line_name_cell_keeps_the_pre_emission_placeholders() {
    let mut session = PlaterSession::load(X1C.to_vec()).unwrap();
    let overrides = ConfigOverrides::default();
    let cell = RefCell::new(None);
    let context = SlicerContext::new(0).with_gcode_filename("input.3mf", &cell);
    let output = slice_plater_plate(
        &mut session,
        PlaterSlice {
            plate: Some(1),
            overrides: &overrides,
            validate_print: false,
        },
        GenerationMetadata::default(),
        context,
    )
    .await
    .unwrap();
    assert_eq!(
        cell.into_inner().unwrap().unwrap(),
        "Probe_PLA_{print_time}.gcode"
    );
    assert_eq!(output.result.finished_filename, "input_PLA_3m37s.gcode");
    assert_eq!(
        output.result.finished_sliced_filename,
        "input_PLA_3m37s.gcode.3mf"
    );
}

#[tokio::test]
async fn finished_name_uses_real_statistics_for_custom_formats() {
    let output = slice_project(
        X1C,
        "测试_grüße.3mf",
        Some("{input_filename_base}_{filament_type[initial_tool]}_{layer_height}_{plate_number}_{print_time}.gcode"),
    )
    .await;
    assert_eq!(
        output.result.finished_filename,
        "测试_grusse_PLA_0.2_01_3m37s.gcode"
    );
}

#[tokio::test]
async fn broken_filename_format_reports_the_original_error() {
    let output = slice_project(X1C, "测试_grüße.3mf", Some("{no_such_variable}")).await;
    assert!(output.result.finished_filename.is_empty());
    assert!(output.result.finished_sliced_filename.is_empty());
    let error = output
        .result
        .finished_filename_error
        .expect("filename error");
    assert!(
        error.starts_with("Processing of the filename_format template failed.\n"),
        "{error}"
    );
}
