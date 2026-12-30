use std::cell::RefCell;

use ares_core::{
    ConfigOverrides, GenerationMetadata, PlaterSession, PlaterSlice, SlicerContext,
    slice_plater_plate,
};

const PROJECT: &[u8] = include_bytes!("../../../tests/parity/seam-paint/x1c-plain.3mf");

async fn finished_name(filename: &str, format: Option<&str>) -> String {
    let session = PlaterSession::load(PROJECT.to_vec()).unwrap();
    let overrides = ConfigOverrides::from_json(
        format
            .map(|format| format!("{{\"filename_format\":\"{format}\"}}"))
            .unwrap_or_else(|| "{}".to_owned())
            .as_bytes(),
    )
    .unwrap();
    let name = RefCell::new(None);
    let context = SlicerContext::new(0).with_gcode_filename(filename, &name);
    slice_plater_plate(
        &session,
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
    name.into_inner().unwrap().unwrap()
}

#[tokio::test]
async fn finished_gcode_name_uses_real_statistics_and_folds_the_project_name() {
    assert_eq!(
        finished_name("测试_grüße.3mf", None).await,
        "测试_grusse_PLA_3m37s.gcode"
    );
}

#[tokio::test]
async fn finished_gcode_name_uses_real_statistics_for_custom_formats() {
    assert_eq!(
        finished_name(
            "测试_grüße.3mf",
            Some("{input_filename_base}_{filament_type[initial_tool]}_{layer_height}_{plate_number}_{print_time}.gcode"),
        )
        .await,
        "测试_grusse_PLA_0.2_01_3m37s.gcode"
    );
}
