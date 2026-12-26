use ares_core::ThumbnailData;

#[path = "gcode_thumbnail_images/project.rs"]
pub(crate) mod project;
#[path = "gcode_thumbnail_images/samples.rs"]
mod samples;
#[path = "gcode_thumbnail_images/support.rs"]
mod support;

use support::Control;

#[test]
fn caller_thumbnail_data_rejects_invalid_dimensions_and_rgba_lengths() {
    assert!(ThumbnailData::new(0, 24, Vec::new()).is_err());
    assert!(ThumbnailData::new(32, 0, Vec::new()).is_err());
    assert!(ThumbnailData::new(32, 24, vec![0; 32 * 24 * 4 - 1]).is_err());
    assert!(ThumbnailData::new(32, 24, vec![0; 32 * 24 * 4 + 1]).is_err());
    assert!(ThumbnailData::new(u32::MAX, u32::MAX, vec![0; 4]).is_err());
    assert!(ThumbnailData::new(1_u32 << 31, 1_u32 << 31, Vec::new()).is_err());
}

#[tokio::test]
async fn supplied_images_preserve_reachable_thumbnail_load_errors() {
    for definitions in [
        "bad",
        "0x24/PNG",
        "1000x24/PNG",
        "32x24/UNKNOWN",
        "bad, 1000x24/PNG",
        "bad, 32x24/UNKNOWN",
        "1000x24/UNKNOWN",
        "bad, 1000x24/UNKNOWN",
    ] {
        support::unchanged(
            project::ENDER3,
            definitions,
            vec![samples::asymmetric()],
            Control::ExistingLoadError,
        )
        .await;
    }
}

#[tokio::test]
async fn empty_caller_images_preserve_complete_stream_without_new_validation() {
    for definitions in [
        "32x24/PNG",
        "32x24/JPG",
        "32x24/QOI",
        "32x24/BTT_TFT",
        "32x24/COLPIC",
        "",
    ] {
        support::unchanged(
            project::ENDER3,
            definitions,
            Vec::new(),
            Control::CompleteStream,
        )
        .await;
    }
    support::unchanged(
        project::ENDER3,
        "bad, 1000x24/UNKNOWN",
        Vec::new(),
        Control::CompleteStream,
    )
    .await;
}

#[tokio::test]
async fn bbl_supplied_images_preserve_complete_stream_and_original_load_errors() {
    support::unchanged(
        project::BBL,
        "32x24/PNG",
        vec![samples::asymmetric()],
        Control::CompleteStream,
    )
    .await;
    // GCode.cpp:4237-4268,6533: multi-object BBL + BTT_TFT fails with Unknown label object id!;
    // single-object BBL + BTT_TFT succeeds with no header/M624.
    support::unchanged(
        project::BBL,
        "32x24/BTT_TFT",
        vec![samples::asymmetric()],
        Control::ExistingLoadError,
    )
    .await;
    support::unchanged(
        project::BBL_SINGLE,
        "32x24/BTT_TFT",
        vec![samples::asymmetric()],
        Control::CompleteStream,
    )
    .await;
    support::unchanged(
        project::BBL,
        "bad, 1000x24/UNKNOWN",
        vec![samples::asymmetric()],
        Control::CompleteStream,
    )
    .await;
}
