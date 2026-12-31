//! What the Prepare view draws for prime towers before a slice: `GLCanvas3D.cpp:3636-3730` and
//! `GLVolumeCollection::load_wipe_tower_preview` (`3DScene.cpp:988-1053`), against the dump of
//! `tools/chain-probe/prime-tower-preview.nix`, generated at runtime.

use std::process::Command;

use ares_core::PlaterSession;

use super::plater_archive::rewrite_archive;
use crate::runner::repo_root;

const KEY: &str = "ARES_PRIME_TOWER_PREVIEW_BIN";
const PROJECT: &str = "Metadata/project_settings.config";

/// One tower; every number as the bits of its `float`.
#[derive(Debug, PartialEq)]
struct Tower {
    plate: usize,
    position: [u32; 2],
    size: [u32; 3],
    rotation: u32,
    filaments: Vec<i32>,
    brim: Vec<[u32; 2]>,
}

fn word(text: &str) -> u32 {
    u32::from_str_radix(text, 16).unwrap()
}

/// `plate N moved M overlaps O pos X Y size W D H angle A filaments F… brim X,Y…`
fn native_tower(line: &str) -> Tower {
    let words: Vec<&str> = line.split_whitespace().collect();
    let filaments = words.iter().position(|item| *item == "filaments").unwrap();
    let brim = words.iter().position(|item| *item == "brim").unwrap();
    Tower {
        plate: words[1].parse().unwrap(),
        position: [word(words[7]), word(words[8])],
        size: [word(words[10]), word(words[11]), word(words[12])],
        rotation: word(words[14]),
        filaments: words[filaments + 1..brim]
            .iter()
            .map(|item| item.parse().unwrap())
            .collect(),
        brim: words[brim + 1..]
            .iter()
            .map(|item| {
                let (x, y) = item.split_once(',').unwrap();
                [word(x), word(y)]
            })
            .collect(),
    }
}

fn ares_towers(project: &[u8]) -> Vec<Tower> {
    let bits = |value: f64| (value as f32).to_bits();
    let profiles = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let catalog = serde_json::json!({
        "vendors": [super::vendor(&profiles, "OrcaFilamentLibrary"), super::vendor(&profiles, "BBL")],
        "imports": [],
    });
    let catalog_json = catalog.to_string();
    let overrides = ares_core::ConfigOverrides::default();
    let session = PlaterSession::load(project.to_vec()).unwrap();
    session
        .prime_tower_previews_with_profiles(ares_core::ProfileSliceRequest {
            filename: "project.3mf",
            catalog_json: &catalog_json,
            selection_json: r#"{"from_project":true}"#,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        })
        .unwrap()
        .into_iter()
        .map(|tower| Tower {
            plate: tower.plate,
            position: tower.position.map(bits),
            size: tower.size.map(bits),
            rotation: bits(tower.rotation),
            filaments: tower.filaments,
            brim: tower
                .brim
                .unwrap_or_default()
                .into_iter()
                .map(|point| point.map(bits))
                .collect(),
        })
        .collect()
}

/// Compares one project and returns the number of towers, or `None` without the program.
fn compare(name: &str, project: &[u8]) -> Option<usize> {
    let bin = crate::native_environment::binary(KEY)?;
    let work = tempfile::tempdir().unwrap();
    let (file, dump) = (work.path().join("project.3mf"), work.path().join("towers"));
    std::fs::write(&file, project).unwrap();
    let output = Command::new(bin)
        .args(["--slice", "0", "--outputdir"])
        .arg(work.path())
        .arg(&file)
        .env("ARES_PRIME_TOWER_PREVIEW_DUMP", &dump)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let native: Vec<Tower> = std::fs::read_to_string(&dump)
        .unwrap()
        .lines()
        .map(native_tower)
        .collect();
    assert_eq!(ares_towers(project), native, "{name}");
    Some(native.len())
}

fn fixture(path: &str) -> Vec<u8> {
    std::fs::read(repo_root().join("tests/parity").join(path)).unwrap()
}

fn edited(path: &str, edits: &[(&str, &str)]) -> Vec<u8> {
    rewrite_archive(&fixture(path), |name, text| {
        (name == PROJECT).then(|| {
            edits.iter().fold(text.to_owned(), |text, (from, to)| {
                assert!(text.contains(from), "{path} has no {from:?}");
                text.replace(from, to)
            })
        })
    })
}

/// One project of every kind the fixtures have: planner, wall, brim, rotation, print sequence.
#[test]
fn towers_of_opened_projects_match_native() {
    let mut towers = 0;
    for path in [
        "tool-change-override-wiping/project.3mf",
        "type1-nozzle-depth-spacing/h2c-rectangle-10.3mf",
        "timelapse-type2-tower-keepout/xplorer-away.3mf",
        "by-object-wipe-tower/xplorer-away.3mf",
        "bbl-type1-tower/enabled.3mf",
        "bbl-type1-tower/h2c-0.6-two-heads.3mf",
        "type1-generated-footprint/brim-off.3mf",
        "by-object-filament-header/ordinary-by-layer-tower.3mf",
        "by-object-filament-header/ordinary-by-object-tower.3mf",
        "type2-tower-entry-z/mytoolchanger-two-tools.3mf",
        "prime-tower-warning/two-extruder.3mf",
        "ordered-brim-owner/plate2-tower-brim.3mf",
    ] {
        let Some(count) = compare(path, &fixture(path)) else {
            return;
        };
        towers += count;
    }
    assert!(towers >= 10, "{towers} towers");
}

/// `ConfigOptionFloats::get_at` answers the first value for a plate without its own.
#[test]
fn two_plates_share_one_stored_position() {
    let path = "validation/print-bed-two-plates.3mf";
    let project = rewrite_archive(&fixture(path), |name, text| {
        if name == "3D/3dmodel.model" {
            let item = text
                .split("<item ")
                .nth(1)
                .and_then(|part| part.split("/>").next())
                .map(|part| format!("<item {part}/>"))
                .expect("item");
            let copy = item.replace("441.439205 115.992105 46", "128.5 128.5 46");
            Some(text.replace("</build>", &format!("{copy}\n </build>")))
        } else if name == "Metadata/model_settings.config" {
            let instance = "<model_instance><metadata key=\"object_id\" value=\"2\"/><metadata key=\"instance_id\" value=\"1\"/><metadata key=\"identify_id\" value=\"134\"/></model_instance>";
            Some(text.replacen(
                "<plate>\n    <metadata key=\"plater_id\" value=\"1\"/>",
                &format!("<plate>\n    <metadata key=\"plater_id\" value=\"1\"/>\n    {instance}"),
                1,
            ))
        } else {
            None
        }
    });
    if let Some(count) = compare(path, &project) {
        assert_eq!(count, 2);
    }
}

/// `estimate_wipe_tower_polygon` puts a position far outside back on the bed.
#[test]
fn a_position_outside_the_bed_is_moved_like_native() {
    let path = "bbl-type1-tower/enabled.3mf";
    for (name, x) in [("right", "900"), ("left", "-300"), ("edge", "253")] {
        let x = format!("\"wipe_tower_x\": [\n\t\t\"{x}\"");
        let project = edited(path, &[("\"wipe_tower_x\": [\n\t\t\"15\"", x.as_str())]);
        compare(name, &project);
    }
}

#[test]
fn walls_and_brims_of_a_type2_tower_match_native() {
    let path = "by-object-filament-header/ordinary-by-layer-tower.3mf";
    let (wall, brim) = (
        "\"wipe_tower_wall_type\": \"rib\"",
        "\"prime_tower_brim_width\": \"3\"",
    );
    for (name, edit) in [
        ("cone", (wall, "\"wipe_tower_wall_type\": \"cone\"")),
        (
            "rectangle",
            (wall, "\"wipe_tower_wall_type\": \"rectangle\""),
        ),
        ("auto brim", (brim, "\"prime_tower_brim_width\": \"-1\"")),
        ("no brim", (brim, "\"prime_tower_brim_width\": \"0\"")),
    ] {
        compare(name, &edited(path, &[edit]));
    }
}

/// Belt printers and one-filament projects show no tower.
#[test]
fn no_tower_without_a_reason() {
    for path in [
        "belt-placement/two-part-wide-nozzle.3mf",
        "adaptive-cubic-bodies/x1c-stock.3mf",
    ] {
        if let Some(count) = compare(path, &fixture(path)) {
            assert_eq!(count, 0, "{path}");
        }
    }
}

/// Four plates of a 256 mm bed: origins of 307.2, which `f32` cannot hold exactly.
#[test]
fn towers_on_four_plates_match_native() {
    let mut session = PlaterSession::load(fixture("bbl-type1-tower/enabled.3mf")).unwrap();
    for _ in 0..3 {
        session.duplicate_plate().unwrap();
    }
    let project = session
        .save_project(&ares_core::ConfigOverrides::default())
        .unwrap();
    if let Some(count) = compare("four plates", &project) {
        assert_eq!(count, 4);
    }
}
