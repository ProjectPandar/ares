//! `Brim.cpp:465–475,712–719`: first-layer clipping by shared collision volume.
use std::{
    fs,
    io::{Cursor, Write},
};

use ares_core::GenerationMetadata;
use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};

const OUTER: &[u8] =
    include_bytes!("../../../../tests/parity/validation/kobra3-centered/0.4-outer-only.3mf");
// The 5 mm brim intersects this rectangle, but the cube ends at X132.5.
const FOOTPRINT: &str = "134x120,140x120,140x135,134x135";
const BOUNDS: [(f64, f64); 2] = [(134.0, 140.0), (120.0, 135.0)];

fn project(z: Option<&str>) -> Vec<u8> {
    let mut settings = application::settings(OUTER).unwrap();
    let volume = z.map_or_else(String::new, |z| format!("{z};{FOOTPRINT}"));
    settings.insert("bed_exclude_volume_mode".to_owned(), json!("shared"));
    settings.insert("bed_exclude_volumes".to_owned(), json!(volume));
    let mut source = ZipArchive::new(Cursor::new(OUTER)).unwrap();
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

fn crosses_rectangle(start: [f64; 2], end: [f64; 2]) -> bool {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for axis in 0..2 {
        let (min, max) = BOUNDS[axis];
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

fn brim_segments(gcode: &str) -> (usize, usize) {
    let mut xy = [0.0; 2];
    let mut brim = false;
    let mut relative_e = false;
    let (mut segments, mut crossings) = (0, 0);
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
            Some("G0" | "G1") => {
                let (end, positive_e) = linear_move(xy, words);
                if brim && positive_e && xy != end {
                    assert!(relative_e, "fixture uses relative extrusion");
                    segments += 1;
                    crossings += usize::from(crosses_rectangle(xy, end));
                }
                xy = end;
            }
            _ => {}
        }
    }
    (segments, crossings)
}

fn linear_move(mut xy: [f64; 2], words: std::str::SplitAsciiWhitespace<'_>) -> ([f64; 2], bool) {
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

fn check(label: &str, z: Option<&str>, crossing: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, &project(z), label);
    let (segments, crossings) = brim_segments(&native.native);
    fs::write(
        native.root.join("native-brim.json"),
        json!({"segments": segments, "crossings": crossings}).to_string(),
    )
    .unwrap();
    assert!(segments > 0, "Native must emit a brim");
    assert_eq!(crossings > 0, crossing, "Native brim crossings: {label}");
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn empty_volume_keeps_brim_crossing() {
    check("brim-volume-empty-", None, true);
}

#[test]
fn first_layer_volume_clips_brim_crossing() {
    check("brim-volume-active-", Some("0..0.25"), false);
}

#[test]
fn elevated_volume_keeps_brim_crossing() {
    check("brim-volume-elevated-", Some("1..1.25"), true);
}
