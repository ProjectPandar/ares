use super::direct_catalog;
#[path = "gcode_thumbnail_images/project.rs"]
pub(crate) mod project;
#[path = "gcode_thumbnail_images/samples.rs"]
mod samples;
#[path = "../../../../tests/support/slice_project.rs"]
mod slice_project_support;
#[path = "gcode_thumbnail_images/support.rs"]
mod support;

use support::Expected;
#[tokio::test]
async fn caller_rgba_png_matches_native_export_through_public_project_slice() {
    support::codec("PNG").await;
}

#[tokio::test]
async fn caller_solid_rgba_png_block_matches_native() {
    support::check(
        "solid-128-png",
        "128x128/PNG",
        vec![samples::Frame {
            size: [128.0, 128.0],
            width: 128,
            height: 128,
            pixels: [55, 147, 64, 255].repeat(128 * 128),
        }],
        Expected::Blocks,
    )
    .await;
}

#[tokio::test]
async fn caller_rgba_jpg_matches_native_export_through_public_project_slice() {
    support::codec("JPG").await;
}

#[tokio::test]
async fn caller_rgba_qoi_matches_native_export_through_public_project_slice() {
    support::codec("QOI").await;
}

#[tokio::test]
async fn caller_rgba_btt_tft_matches_native_export_through_public_project_slice() {
    support::codec("BTT_TFT").await;
}

#[tokio::test]
async fn caller_rgba_colpic_matches_native_export_through_public_project_slice() {
    support::codec("COLPIC").await;
}

#[tokio::test]
async fn jpg_partial_mcus_match_native() {
    support::check(
        "jpg-partial-mcus",
        "31x23/JPG",
        vec![samples::high_color(31, 23)],
        Expected::Blocks,
    )
    .await;
}

#[tokio::test]
async fn colpic_at_size_cap_with_palette_overflow_matches_native() {
    support::check(
        "colpic-at-cap",
        "512x37/COLPIC",
        vec![samples::high_color(512, 37)],
        Expected::Blocks,
    )
    .await;
}

#[tokio::test]
async fn colpic_width_capping_with_palette_overflow_matches_native() {
    support::check(
        "colpic-width-cap",
        "513x37/COLPIC",
        vec![samples::high_color(513, 37)],
        Expected::Blocks,
    )
    .await;
}

#[tokio::test]
async fn colpic_height_capping_with_palette_overflow_matches_native() {
    support::check(
        "colpic-height-cap",
        "37x513/COLPIC",
        vec![samples::high_color(37, 513)],
        Expected::Blocks,
    )
    .await;
}

#[tokio::test]
async fn mixed_and_repeated_definitions_keep_native_order_tags_and_btt_terminators() {
    for definitions in [
        "32x24/PNG, 32x24/JPG, 32x24/QOI, 32x24/BTT_TFT, 32x24/COLPIC, 32x24/PNG, 32x24/COLPIC",
        "32x24/PNG, 32x24/BTT_TFT",
        "32x24/BTT_TFT, 32x24/PNG",
    ] {
        support::check(
            "mixed-repeated",
            definitions,
            vec![samples::asymmetric()],
            Expected::Blocks,
        )
        .await;
    }
}

#[tokio::test]
async fn fractional_requested_size_emits_actual_frame_dimensions_like_native() {
    let mut frame = samples::asymmetric();
    frame.size = [32.75, 24.5];
    support::check(
        "fractional",
        "32.75x24.5/PNG",
        vec![frame],
        Expected::Blocks,
    )
    .await;
}

#[tokio::test]
async fn missing_frames_and_empty_definitions_emit_no_blocks_or_other_changes() {
    support::check(
        "missing",
        "64x48/PNG",
        vec![samples::asymmetric()],
        Expected::Empty,
    )
    .await;
    support::check(
        "subpixel-missing",
        "0.25x0.75/PNG",
        vec![samples::asymmetric()],
        Expected::Empty,
    )
    .await;
    support::check("empty-frames", "32x24/PNG", Vec::new(), Expected::Empty).await;
    support::check(
        "empty-definitions",
        "",
        vec![samples::asymmetric()],
        Expected::Empty,
    )
    .await;
}
