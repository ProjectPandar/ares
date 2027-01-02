//! Where a dragged prime tower stops: the wipe tower branch of `Selection::translate`
//! (`Selection.cpp:1297-1324`) against `tools/chain-probe/prime-tower-clamp.nix`.

use std::io::Write;
use std::process::{Command, Stdio};

use ares_core::PlaterSession;
use serde_json::{Value, json};

use super::plater_archive::rewrite_archive;
use crate::runner::repo_root;

const KEY: &str = "ARES_PRIME_TOWER_CLAMP_BIN";
const PROJECT: &str = "Metadata/project_settings.config";

type Bounds = [[f64; 2]; 2];
/// 35 x 21.5 mm with a 3 mm brim.
const TOWER: Bounds = [[-3.0, -3.0], [38.0, 24.5]];

/// A bed as profiles write it: the corners and the area of each nozzle.
struct Bed {
    printable_area: Value,
    extruder_printable_area: Value,
}

fn vendor_bed(profile: &str) -> Bed {
    let path = repo_root()
        .join("OrcaSlicer/resources/profiles")
        .join(profile);
    let mut settings: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut take = |key: &str| settings.get_mut(key).map_or_else(|| json!([]), Value::take);
    Bed {
        printable_area: take("printable_area"),
        extruder_printable_area: take("extruder_printable_area"),
    }
}

/// A project with three plates of this bed.
fn session(bed: &Bed) -> PlaterSession {
    let project =
        std::fs::read(repo_root().join("tests/parity/bbl-type1-tower/enabled.3mf")).unwrap();
    let project = rewrite_archive(&project, |name, text| {
        (name == PROJECT).then(|| {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["printable_area"] = bed.printable_area.clone();
            settings["extruder_printable_area"] = bed.extruder_printable_area.clone();
            settings.to_string()
        })
    });
    let mut session = PlaterSession::load(project).unwrap();
    for _ in 0..2 {
        session.duplicate_plate().unwrap();
    }
    session
}

fn points(text: &str) -> Value {
    text.split(',')
        .map(|point| {
            let (x, y) = point.split_once('x').unwrap();
            json!([x.parse::<f64>().unwrap(), y.parse::<f64>().unwrap()])
        })
        .collect()
}

fn texts(value: &Value) -> Vec<&str> {
    let texts = value.as_array().unwrap().iter();
    texts.map(|text| text.as_str().unwrap()).collect()
}

fn native_stops(cases: &Value) -> Option<Vec<[f64; 2]>> {
    let bin = crate::native_environment::binary(KEY)?;
    let mut probe = Command::new(bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = probe.stdin.take().unwrap();
    input.write_all(cases.to_string().as_bytes()).unwrap();
    drop(input);
    let output = probe.wait_with_output().unwrap();
    assert!(output.status.success());
    Some(serde_json::from_slice(&output.stdout).unwrap())
}

/// Drags the tower of each `(plate, position, bounds)` on this bed; positions are the plate's own.
fn compare(name: &str, bed: &Bed, drags: &[(usize, [f64; 2], Bounds)]) {
    let session = session(bed);
    let plates = session.plates();
    let cases = drags
        .iter()
        .map(|(plate, wanted, bounds)| {
            json!({
                "bounds": bounds,
                "wanted": wanted,
                "origin": plates[*plate].origin,
                "printable_area": points(&texts(&bed.printable_area).join(",")),
                "extruder_printable_area":
                    texts(&bed.extruder_printable_area).into_iter().map(points).collect::<Value>(),
            })
        })
        .collect();
    let Some(native) = native_stops(&cases) else {
        return;
    };
    for ((plate, wanted, bounds), native) in drags.iter().zip(native) {
        let origin = plates[*plate].origin;
        let position = [wanted[0] + origin[0], wanted[1] + origin[1]];
        let stop = session.clamp_prime_tower(*plate, *bounds, position);
        for axis in 0..2 {
            let ares = stop[axis] - origin[axis];
            assert!(
                (ares - native[axis]).abs() < 1e-9,
                "{name}: plate {plate}, {wanted:?}, axis {axis}: {ares} instead of {}",
                native[axis]
            );
        }
    }
}

#[test]
fn a_rectangular_bed_stops_only_the_violated_axis() {
    let bed = Bed {
        printable_area: json!(["0x0", "256x0", "256x256", "0x256"]),
        extruder_printable_area: json!([]),
    };
    compare(
        "X1C",
        &bed,
        &[
            (0, [165.0, 216.25], TOWER),
            (0, [-40.0, 100.5], TOWER),
            (0, [300.0, 100.5], TOWER),
            (0, [100.5, -40.0], TOWER),
            (0, [100.5, 300.0], TOWER),
            (0, [400.0, 400.0], TOWER),
            // Wider than the bed: the original leaves it where the mouse is.
            (0, [30.0, 300.0], [[-3.0, -3.0], [260.0, 24.5]]),
            // 307.2, the origin of the other plates, is no `float`.
            (1, [-40.0, 100.5], TOWER),
            (1, [300.0, 300.0], TOWER),
            (2, [300.0, 300.0], TOWER),
            (2, [-40.0, -40.0], TOWER),
        ],
    );
}

#[test]
fn a_round_bed_stops_at_its_outline() {
    let bed = vendor_bed("FLSun/machine/FLSun QQ-S Pro 0.4 nozzle.json");
    compare(
        "FLSun QQ-S Pro",
        &bed,
        &[
            (0, [-20.0, -10.0], TOWER),
            (0, [140.0, 10.0], TOWER),
            (0, [90.0, 90.0], TOWER),
            (0, [-140.0, -60.0], TOWER),
            (1, [140.0, 10.0], TOWER),
            (2, [90.0, -140.0], TOWER),
        ],
    );
}

/// `get_shared_poly`: the tower stays where both nozzles reach; without such an area it stays on
/// the plate.
#[test]
fn two_nozzles_stop_at_their_common_area() {
    let h2d = vendor_bed("BBL/machine/Bambu Lab H2D 0.4 nozzle.json");
    let strips = [
        (0, [320.0, 150.0], TOWER),
        (0, [2.0, 150.0], TOWER),
        (1, [320.0, 330.0], TOWER),
    ];
    compare("H2D", &h2d, &strips);
    for (name, areas) in [
        (
            "no common area",
            json!(["0x0,100x0,100x320,0x320", "200x0,350x0,350x320,200x320"]),
        ),
        (
            "an area that is no shape",
            json!(["0x0", "25x0,350x0,350x320,25x320"]),
        ),
    ] {
        let bed = Bed {
            printable_area: h2d.printable_area.clone(),
            extruder_printable_area: areas,
        };
        compare(name, &bed, &strips);
    }
}
