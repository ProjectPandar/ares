use std::fs;

use crate::slice_project_support::slice_project;
use ares_core::{GenerationMetadata, SlicerContext, ThumbnailData};
use serde_json::json;
use sha2::{Digest as _, Sha256};

use super::{project, samples::Frame};

pub enum Control {
    CompleteStream,
    ExistingLoadError,
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub async fn unchanged(fixture: &[u8], definitions: &str, frames: Vec<Frame>, control: Control) {
    let work = tempfile::Builder::new()
        .prefix("gcode-thumbnail-control-")
        .tempdir()
        .unwrap()
        .keep();
    let input = project::make(fixture, definitions);
    fs::write(work.join("input.3mf"), &input).unwrap();
    let baseline =
        slice_project(&input, GenerationMetadata::default(), SlicerContext::new(0)).await;
    let images = frames
        .into_iter()
        .map(|frame| ThumbnailData::new(frame.width, frame.height, frame.pixels).unwrap())
        .collect();
    let actual = slice_project(
        &input,
        GenerationMetadata::default(),
        SlicerContext::new(0).with_thumbnail_images(images),
    )
    .await;
    let outcome = match control {
        Control::CompleteStream => {
            let baseline = baseline.unwrap();
            let actual = actual.unwrap();
            fs::write(work.join("image-free.gcode"), &baseline).unwrap();
            fs::write(work.join("ares.gcode"), &actual).unwrap();
            assert_eq!(
                actual, baseline,
                "complete no-export control changed: {work:?}"
            );
            json!({"kind":"complete-stream", "sha256":hash(&actual)})
        }
        Control::ExistingLoadError => match (baseline, actual) {
            (Err(baseline), Err(actual)) => {
                let baseline = baseline.to_string();
                let actual = actual.to_string();
                fs::write(work.join("image-free.error.txt"), &baseline).unwrap();
                fs::write(work.join("ares.error.txt"), &actual).unwrap();
                assert_eq!(actual, baseline, "original load error changed: {work:?}");
                json!({"kind":"existing-load-error", "message":actual})
            }
            (Ok(baseline), Err(actual)) => {
                let actual = actual.to_string();
                fs::write(work.join("image-free.gcode"), &baseline).unwrap();
                fs::write(work.join("ares.error.txt"), &actual).unwrap();
                assert!(
                    actual.contains("thumbnail"),
                    "supplied image error changed: {actual:?} ({work:?})"
                );
                json!({"kind":"supplied-image-load-error", "message":actual})
            }
            (baseline, actual) => panic!(
                "unexpected thumbnail outcome baseline={} actual={} ({work:?})",
                baseline.is_ok(),
                actual.is_ok()
            ),
        },
    };
    fs::write(
        work.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "thumbnails":definitions, "input_sha256":hash(&input), "outcome":outcome,
            "comparison":"original Ares image-free result, not a Native image oracle"
        }))
        .unwrap(),
    )
    .unwrap();
}
