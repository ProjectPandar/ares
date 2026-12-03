//! `Brim.cpp:465–475,687–720`: per-object first-layer clipping by shared collision volumes.
use std::{
    fs,
    io::{Cursor, Write},
};

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};

#[path = "brim_bed_exclusion/per_extruder.rs"]
mod per_extruder;

struct BrimProject {
    archive: &'static [u8],
    bounds: [(f64, f64); 2],
    split_y: Option<f64>,
    tool_matches_band: bool,
}

// Both cubes end at X132.5. The volume starts inside the brim, outside the model.
const ONE_CUBE: BrimProject = BrimProject {
    archive: include_bytes!(
        "../../../../../tests/parity/validation/kobra3-centered/0.4-outer-only.3mf"
    ),
    bounds: [(134.0, 140.0), (120.0, 135.0)],
    split_y: None,
    tool_matches_band: false,
};
const TWO_CUBES: BrimProject = BrimProject {
    archive: include_bytes!(
        "../../../../../tests/parity/validation/kobra3-centered/0.4-outer-only-two-objects.3mf"
    ),
    bounds: [(134.0, 140.0), (120.0, 170.0)],
    split_y: Some(145.0),
    tool_matches_band: false,
};

fn project(case: &BrimProject, z: Option<&str>) -> Vec<u8> {
    let volume = z.map_or_else(String::new, |z| volume_definition(z, case.bounds));
    project_with_settings(case.archive, |settings| {
        settings.insert("bed_exclude_volume_mode".to_owned(), json!("shared"));
        settings.insert("bed_exclude_volumes".to_owned(), json!(volume));
    })
}

fn volume_definition(z: &str, [(x_min, x_max), (y_min, y_max)]: [(f64, f64); 2]) -> String {
    format!("{z};{x_min}x{y_min},{x_max}x{y_min},{x_max}x{y_max},{x_min}x{y_max}")
}

fn project_with_settings(archive: &[u8], modify: impl FnOnce(&mut Map<String, Value>)) -> Vec<u8> {
    let mut settings = application::settings(archive).unwrap();
    modify(&mut settings);
    let mut source = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut dest = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let entry = source.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            dest.start_file(entry.name(), SimpleFileOptions::default())
                .unwrap();
            dest.write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else {
            dest.raw_copy_file(entry).unwrap();
        }
    }
    dest.finish().unwrap().into_inner()
}

fn crosses_rectangle(start: [f64; 2], end: [f64; 2], bounds: [(f64, f64); 2]) -> bool {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for axis in 0..2 {
        let (min, max) = bounds[axis];
        let delta = end[axis] - start[axis];
        if delta == 0.0 {
            if !(min < start[axis] && start[axis] < max) {
                return false;
            }
        } else {
            let a = (min - start[axis]) / delta;
            let b = (max - start[axis]) / delta;
            lo = lo.max(a.min(b));
            hi = hi.min(a.max(b));
        }
    }
    lo < hi
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
struct BrimSegments {
    segments: usize,
    crossings: usize,
}

fn brim_segments(gcode: &str, case: &BrimProject) -> Vec<BrimSegments> {
    let mut xy = [0.0; 2];
    let mut brim = false;
    let mut relative_e = false;
    let mut tool = None;
    let mut counts = vec![BrimSegments::default(); 1 + usize::from(case.split_y.is_some())];
    for line in gcode
        .lines()
        .take_while(|line| *line != "; EXECUTABLE_BLOCK_END")
    {
        if let Some(role) = line.strip_prefix(";TYPE:") {
            brim = role == "Brim";
        }
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        match words.next() {
            Some("M83") => relative_e = true,
            Some("M82") => relative_e = false,
            Some(command @ ("G0" | "G1" | "G2" | "G3")) => {
                let (end, positive_e) = motion_endpoint(xy, words);
                let start = std::mem::replace(&mut xy, end);
                if !brim || !positive_e {
                    continue;
                }
                assert!(matches!(command, "G0" | "G1"), "fixture brim is linear");
                if start == end {
                    continue;
                }
                assert!(relative_e, "fixture uses relative extrusion");
                let object = case.split_y.map_or(0, |boundary| {
                    assert_eq!(start[1] < boundary, end[1] < boundary, "separate brims");
                    usize::from(start[1] >= boundary)
                });
                if case.tool_matches_band {
                    assert_eq!(tool, Some(object), "brim tool for object {object}");
                }
                counts[object].segments += 1;
                counts[object].crossings += usize::from(crosses_rectangle(start, end, case.bounds));
            }
            Some(command) => {
                if let Some(id) = command.strip_prefix('T') {
                    tool = id.parse::<usize>().ok();
                }
            }
            None => {}
        }
    }
    counts
}

fn motion_endpoint(
    mut xy: [f64; 2],
    words: std::str::SplitAsciiWhitespace<'_>,
) -> ([f64; 2], bool) {
    let mut positive_e = false;
    for word in words {
        let (axis, value) = word.split_at(1);
        match axis {
            "X" => xy[0] = value.parse().unwrap(),
            "Y" => xy[1] = value.parse().unwrap(),
            "E" => positive_e = value.parse::<f64>().unwrap() > 0.0,
            _ => {}
        }
    }
    (xy, positive_e)
}

fn check(case: &BrimProject, label: &str, z: Option<&str>, crossing: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, &project(case, z), label);
    let counts = brim_segments(&native.native, case);
    fs::write(
        native.root.join("native-brim.json"),
        serde_json::to_vec(&counts).unwrap(),
    )
    .unwrap();
    for (object, counts) in counts.iter().enumerate() {
        assert!(
            counts.segments > 0,
            "Native must emit a brim for object {object}"
        );
        assert_eq!(
            counts.crossings > 0,
            crossing,
            "Native brim crossings for object {object}"
        );
    }
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn empty_volume_keeps_brim_crossing() {
    check(&ONE_CUBE, "brim-volume-empty-", None, true);
}

#[test]
fn first_layer_volume_clips_brim_crossing() {
    check(&ONE_CUBE, "brim-volume-active-", Some("0..0.25"), false);
}

#[test]
fn elevated_volume_keeps_brim_crossing() {
    check(&ONE_CUBE, "brim-volume-elevated-", Some("1..1.25"), true);
}

#[test]
fn empty_volume_keeps_crossings_at_both_outer_brims() {
    check(&TWO_CUBES, "two-brims-volume-empty-", None, true);
}

#[test]
fn first_layer_volume_clips_both_outer_brims() {
    check(
        &TWO_CUBES,
        "two-brims-volume-active-",
        Some("0..0.25"),
        false,
    );
}
