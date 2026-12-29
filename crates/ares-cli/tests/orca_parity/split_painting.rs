//! Split painting preservation and remapping against the 2.5.5 model probe
//! (`tools/chain-probe/split-painting.nix`: Model.cpp:2233-2360,2978-3040).

use std::{fs, path::PathBuf, process::Command};

use ares_core::{ConfigOverrides, PlaterSession};
use serde_json::Value;

#[path = "../../../../crates/ares-core/tests/split_painting_support.rs"]
mod support;
use support::{PaintMap, cut_records, paint_maps, part_parametric};

const TWO_PARTS: &[u8] =
    include_bytes!("../../../../tests/parity/split-painting/two-parts-painted.3mf");
const ONE_PART: &[u8] =
    include_bytes!("../../../../tests/parity/split-painting/one-part-shells-painted.3mf");
const META_PART: &[u8] = include_bytes!("../../../../tests/parity/split-painting/meta-part.3mf");

#[test]
fn split_painting_matches_native_model_probe() {
    let Some(probe) = probe_environment("split painting probe") else {
        return;
    };
    for (fixture, bytes, modes) in [
        ("two-parts", TWO_PARTS, &["objects"][..]),
        ("one-part-shells", ONE_PART, &["objects", "parts"][..]),
    ] {
        for &mode in modes {
            for keep in [false, true] {
                check_painting_case(&probe, fixture, bytes, mode, keep);
            }
        }
    }
}

fn check_painting_case(probe: &Probe, fixture: &str, bytes: &[u8], mode: &str, keep: bool) {
    let (_, native) = probe.run(bytes, mode, keep, "split-painting-probe-");
    assert_eq!(native["ok"], true);
    let mut session = PlaterSession::load(bytes.to_vec()).unwrap();
    if mode == "objects" {
        session
            .split_to_objects_with_painting(0, false, keep)
            .unwrap();
    } else {
        session.split_to_parts_with_painting(0, 0, keep).unwrap();
    }
    let actual = paint_maps(&session.save_project(&ConfigOverrides::default()).unwrap());
    let expected = probe_paint_maps(&native["reopened"]);
    assert_eq!(
        actual, expected,
        "{fixture} {mode} keep={keep}: painting triangle by triangle"
    );
    let native_before = probe_paint_maps(&native["after_split"]);
    assert_eq!(
        expected, native_before,
        "{fixture} {mode} keep={keep}: native reopened painting"
    );
}

#[test]
fn split_metadata_matches_native_probe() {
    let Some(probe) = probe_environment("split metadata probe") else {
        return;
    };
    for (mode, objects) in [("objects", true), ("parts", false)] {
        check_metadata_case(&probe, mode, objects);
    }
}

fn check_metadata_case(probe: &Probe, mode: &str, objects: bool) {
    let (native_saved, _) = probe.run(META_PART, mode, true, "split-meta-probe-");
    let mut session = PlaterSession::load(META_PART.to_vec()).unwrap();
    if objects {
        session
            .split_to_objects_with_painting(0, false, true)
            .unwrap();
    } else {
        session.split_to_parts_with_painting(0, 0, true).unwrap();
    }
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(
        part_parametric(&saved),
        part_parametric(&native_saved),
        "meta {mode}: parametric part tags"
    );
    assert_eq!(
        cut_records(&saved),
        cut_records(&native_saved),
        "meta {mode}: cut information"
    );
}

struct Probe {
    binary: PathBuf,
    resources: PathBuf,
}

impl Probe {
    fn run(&self, bytes: &[u8], mode: &str, keep: bool, prefix: &str) -> (Vec<u8>, Value) {
        let root = tempfile::Builder::new()
            .prefix(prefix)
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("input.3mf");
        fs::write(&input, bytes).unwrap();
        let data = root.join("data");
        fs::create_dir_all(&data).unwrap();
        let out = root.join("native.3mf");
        let manifest = root.join("manifest.json");
        let output = Command::new(&self.binary)
            .args([mode, if keep { "1" } else { "0" }])
            .arg(&input)
            .arg(&self.resources)
            .arg(&data)
            .arg(&out)
            .arg(&manifest)
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{prefix}{mode} keep={keep}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let native = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        (fs::read(&out).unwrap(), native)
    }
}

fn probe_environment(skip: &str) -> Option<Probe> {
    let Some(binary) = std::env::var_os("ARES_ORCA_SPLIT_PAINTING_BIN").map(PathBuf::from) else {
        eprintln!("SKIPPED: ARES_ORCA_SPLIT_PAINTING_BIN is unset; {skip} not executed");
        return None;
    };
    let resources = std::env::var_os("ARES_ORCA_RESOURCES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::runner::repo_root().join("OrcaSlicer/resources"));
    Some(Probe { binary, resources })
}

fn volume_paint_map(volume: &Value) -> PaintMap {
    let mut map = PaintMap::new();
    for (key, field) in [
        ("supports", "paint_supports"),
        ("seam", "paint_seam"),
        ("color", "paint_color"),
        ("fuzzy", "paint_fuzzy_skin"),
    ] {
        for (triangle, code) in volume["paint"][key].as_object().unwrap() {
            map.entry(triangle.parse().unwrap())
                .or_default()
                .insert(field.to_owned(), code.as_str().unwrap().to_owned());
        }
    }
    map
}

fn probe_paint_maps(model: &Value) -> Vec<PaintMap> {
    let mut maps = Vec::new();
    for object in model["objects"].as_array().unwrap() {
        for volume in object["volumes"].as_array().unwrap() {
            maps.push(volume_paint_map(volume));
        }
    }
    maps
}
