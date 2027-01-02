use std::fmt::Debug;

use ares_core::{
    Clipboard, ConfigOverrides, CustomGCodeInfo, CustomGCodeMode, PlaterSession as CoreSession,
    gcode_processor::{CustomGCodeItem, CustomGCodeType},
};
use ares_wasm::{PlaterSession, VertexBuffers};

const BASE: &[u8] =
    include_bytes!("../../../tests/parity/ordered-brim-owner/plate2-tower-brim.3mf");
const FILENAME: &str = "three-plates.3mf";

fn three_plate_project() -> Vec<u8> {
    let mut session = CoreSession::load(BASE.to_vec()).unwrap();
    session.add_plate().unwrap();
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.select_plate(1).unwrap();
    session.paste_objects(&clipboard).unwrap();
    session.translate_instance(2, 0, [40.0, 0.0, 0.0]).unwrap();
    session.copy_objects(&[(1, 0)], &mut clipboard).unwrap();
    session.select_plate(2).unwrap();
    session.paste_objects(&clipboard).unwrap();
    session
        .set_plate_custom_gcodes(
            1,
            CustomGCodeInfo {
                mode: CustomGCodeMode::MultiAsSingle,
                gcodes: vec![CustomGCodeItem {
                    print_z: 0.6,
                    kind: CustomGCodeType::ColorChange,
                    raw_kind: CustomGCodeType::ColorChange.number(),
                    extruder: 1,
                    color: "#00FF00".into(),
                    extra: String::new(),
                }],
            },
        )
        .unwrap();
    let bytes = session.save_project(&ConfigOverrides::default()).unwrap();
    let check = CoreSession::load(bytes.clone()).unwrap();
    assert_eq!(check.plates().len(), 3);
    assert!(check.plates()[1].instances.len() >= 2);
    let custom = check.plate_custom_gcodes(1).unwrap();
    assert!(
        custom
            .gcodes
            .iter()
            .any(|item| item.kind == CustomGCodeType::ColorChange)
    );
    bytes
}

fn assert_bytes(label: &str, expected: &[u8], actual: &[u8]) {
    assert_eq!(
        expected.len(),
        actual.len(),
        "{label}: lengths differ ({} expected, {} actual)",
        expected.len(),
        actual.len()
    );
    if expected != actual {
        let first = expected
            .iter()
            .zip(actual)
            .position(|(a, b)| a != b)
            .unwrap();
        panic!(
            "{label}: first difference at byte {first}: expected {}, actual {}",
            expected[first], actual[first]
        );
    }
}

fn assert_values<T: PartialEq + Debug>(label: &str, expected: &[T], actual: &[T]) {
    assert_eq!(expected, actual, "{label}");
}

struct ViewerEvidence {
    range: Vec<u32>,
    views: Vec<(String, Vec<u8>, Vec<u8>, String)>,
    slider: Vec<u32>,
    slider_ids: Vec<u32>,
    thumbs: Vec<u32>,
    moves_range: Vec<u32>,
    marker: Vec<u32>,
    enabled_counts: Vec<u32>,
    enabled_segments: Vec<u32>,
    enabled_options: Vec<u32>,
    layer_zs: Vec<u32>,
    layer_times: Vec<u32>,
    tool_colors: Vec<u8>,
    tool_colors_rgba: Vec<u8>,
    color_print_colors: Vec<u8>,
    color_print_colors_rgba: Vec<u8>,
    toolpaths_obj: Vec<u8>,
}

fn viewer_evidence(vertices: &mut VertexBuffers) -> ViewerEvidence {
    let layers = [0, 1];
    let roles = u32::MAX;
    let options = 0u16;
    let range = vertices.view_range(layers[0], layers[1], roles, options);
    let mut views = Vec::new();
    let count = vertices.count() as u32;
    for view in ["FeatureType", "ColorPrint"] {
        vertices
            .prepare_vertex_colors(view, roles, options)
            .unwrap();
        let rgb = vertices.vertex_colors_range(0, count).unwrap();
        let rgba = vertices.vertex_colors_rgba_range(0, count).unwrap();
        let range_json = vertices.color_range(view).unwrap();
        views.push((view.to_owned(), rgb, rgba, range_json));
    }
    let slider = vertices.moves_slider(layers[0], layers[1], roles, options);
    let slider_ids = vertices.slider_gcode_ids_range(0, slider[2]).unwrap();
    let thumbs = vertices.set_moves_higher(slider[1] as i32);
    let moves_range = vertices.set_moves_range().unwrap();
    let marker = vertices.tool_marker();
    let enabled_counts = vertices.prepare_enabled_indices();
    let enabled_segments = vertices
        .enabled_segments_range(0, enabled_counts[0])
        .unwrap();
    let enabled_options = vertices
        .enabled_options_range(0, enabled_counts[1])
        .unwrap();
    let layer_zs = vertices
        .take_layer_zs()
        .into_iter()
        .map(f32::to_bits)
        .collect();
    let layer_times = vertices
        .take_layer_times()
        .into_iter()
        .map(f32::to_bits)
        .collect();
    let tool_colors = vertices.take_tool_colors();
    let tool_colors_rgba = vertices.take_tool_colors_rgba();
    let color_print_colors = vertices.take_color_print_colors();
    let color_print_colors_rgba = vertices.take_color_print_colors_rgba();
    let toolpaths_obj = vertices.export_toolpaths_obj_bytes("plate2.gcode").unwrap();
    ViewerEvidence {
        range,
        views,
        slider,
        slider_ids,
        thumbs,
        moves_range,
        marker,
        enabled_counts,
        enabled_segments,
        enabled_options,
        layer_zs,
        layer_times,
        tool_colors,
        tool_colors_rgba,
        color_print_colors,
        color_print_colors_rgba,
        toolpaths_obj,
    }
}

fn compare_evidence(expected: ViewerEvidence, actual: ViewerEvidence) {
    assert_values("viewRange", &expected.range, &actual.range);
    assert_eq!(expected.views.len(), actual.views.len());
    for ((ev, ergb, ergba, erange), (av, argb, argba, arange)) in
        expected.views.iter().zip(&actual.views)
    {
        assert_eq!(ev, av);
        assert_bytes(&format!("viewColors {ev} RGB"), ergb, argb);
        assert_bytes(&format!("viewColors {ev} RGBA"), ergba, argba);
        assert_eq!(erange, arange, "viewColors {ev} colorRange");
    }
    assert_values("movesSlider", &expected.slider, &actual.slider);
    assert_values("movesSlider ids", &expected.slider_ids, &actual.slider_ids);
    assert_values("setMovesHigher", &expected.thumbs, &actual.thumbs);
    assert_values("setMovesRange", &expected.moves_range, &actual.moves_range);
    assert_values("toolMarker", &expected.marker, &actual.marker);
    assert_values(
        "prepareEnabledIndices",
        &expected.enabled_counts,
        &actual.enabled_counts,
    );
    assert_values(
        "enabledSegmentsRange",
        &expected.enabled_segments,
        &actual.enabled_segments,
    );
    assert_values(
        "enabledOptionsRange",
        &expected.enabled_options,
        &actual.enabled_options,
    );
    assert_values("layerZs", &expected.layer_zs, &actual.layer_zs);
    assert_values("layerTimes", &expected.layer_times, &actual.layer_times);
    assert_values("toolColors", &expected.tool_colors, &actual.tool_colors);
    assert_values(
        "toolColorsRgba",
        &expected.tool_colors_rgba,
        &actual.tool_colors_rgba,
    );
    assert_values(
        "colorPrintColors",
        &expected.color_print_colors,
        &actual.color_print_colors,
    );
    assert_values(
        "colorPrintColorsRgba",
        &expected.color_print_colors_rgba,
        &actual.color_print_colors_rgba,
    );
    assert_bytes(
        "exportToolpathsObj",
        &expected.toolpaths_obj,
        &actual.toolpaths_obj,
    );
}

#[tokio::test]
async fn helper_slice_hand_over_matches_a_direct_slice_byte_for_byte() {
    let project = three_plate_project();
    let overrides = ConfigOverrides::default();

    let mut reference = PlaterSession::new(project.clone(), FILENAME.to_owned()).unwrap();
    let mut reference_plate1 = reference
        .slice_processed(Some(1), None, false, None, None)
        .await
        .unwrap();
    let reference_gcode1 = reference_plate1.take_gcode();
    let mut reference_output = reference
        .slice_processed(Some(2), None, false, None, None)
        .await
        .unwrap();
    let reference_gcode2 = reference_output.take_gcode();
    let mut reference_vertices = reference_output.take_vertices();
    let reference_evidence = viewer_evidence(&mut reference_vertices);
    assert!(!reference_evidence.toolpaths_obj.is_empty());
    assert!(!reference_evidence.slider_ids.is_empty());
    assert!(
        reference_evidence
            .views
            .iter()
            .all(|(_, rgb, rgba, _)| !rgb.is_empty() && !rgba.is_empty())
    );
    let reference_plate_export = reference
        .export_sliced_file_bytes(&overrides, vec![(2, reference_gcode2.clone())])
        .unwrap();
    let reference_all_export = reference
        .export_sliced_file_bytes(
            &overrides,
            vec![(1, reference_gcode1.clone()), (2, reference_gcode2.clone())],
        )
        .unwrap();

    let mut helper = PlaterSession::new(project.clone(), FILENAME.to_owned()).unwrap();
    helper.enable_slice_hand_over();
    let mut helper_output = helper
        .slice_processed(Some(2), None, false, None, None)
        .await
        .unwrap();
    let helper_gcode2 = helper_output.take_gcode();
    assert_bytes("slice G-code", &reference_gcode2, &helper_gcode2);
    let handover = helper.take_slice_hand_over_data(2).unwrap();

    let mut main = PlaterSession::new(project, FILENAME.to_owned()).unwrap();
    let mut main_plate1 = main
        .slice_processed(Some(1), None, false, None, None)
        .await
        .unwrap();
    let main_gcode1 = main_plate1.take_gcode();
    assert_bytes("plate 1 G-code", &reference_gcode1, &main_gcode1);
    let mut main_vertices = main.accept_slice_hand_over_data(2, &handover).unwrap();
    let main_plate_export = main
        .export_sliced_file_bytes(&overrides, vec![(2, helper_gcode2.clone())])
        .unwrap();
    let main_all_export = main
        .export_sliced_file_bytes(&overrides, vec![(1, main_gcode1), (2, helper_gcode2)])
        .unwrap();
    assert_bytes(
        "exportSlicedFile plate",
        &reference_plate_export,
        &main_plate_export,
    );
    assert_bytes(
        "exportSlicedFile all plates",
        &reference_all_export,
        &main_all_export,
    );
    let main_evidence = viewer_evidence(&mut main_vertices);
    compare_evidence(reference_evidence, main_evidence);
}
