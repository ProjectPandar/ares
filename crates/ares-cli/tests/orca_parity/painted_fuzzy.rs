//! PrintObjectSlice.cpp:1033–1141,1227–1241 / FuzzySkin.cpp:561–684,722–866 at v2.5.0 40ecc66f7.
//! Success-required complete-output parity; failure inventory: painted-fuzzy-skin-spec.md.

use crate::runner::{
    native_api_cli::{NativeCase, sha},
    native_stream_case,
};
use serde_json::{Value, json};
use std::fs;

pub(super) const UPSTREAM: &[&str] = &[
    "Format/bbs_3mf.cpp:330,3824,5058-5078,7339-7346",
    "PrintApply.cpp:1081-1110",
    "MultiMaterialSegmentation.cpp:1955-2194,2211-2226",
    "PrintObjectSlice.cpp:1033-1141,1227-1243",
    "Feature/FuzzySkin/FuzzySkin.cpp:415-473,502-684,722-866",
    "LayerRegion.cpp:170-173",
    "PerimeterGenerator.cpp:407-424,2645-2647",
];
// (label, input sha256, fuzzy_skin_mode, wall_generator, spiral_mode, thin-wall)
const CASES: [(&str, &str, &str, &str, &str, bool); 11] = [
    (
        "stock-fuzzy-unpainted",
        "603c3228513e194c6fccabea843ba3640b3b96aefa7b4728ea902c9f59fa8357",
        "displacement",
        "classic",
        "0",
        false,
    ),
    (
        "stock-fuzzy-painted-face",
        "3d3401362eb9904e84999b2e2ab6368137e521702f4ebb26dec779608ada0f22",
        "displacement",
        "classic",
        "0",
        false,
    ),
    (
        "stock-fuzzy-painted-face-ripple-extrusion",
        "988b5c231c7ae6bd4e11a4ca2eec8db7d5b8c93af69c1f9af6def11cae30426c",
        "extrusion",
        "classic",
        "0",
        false,
    ),
    (
        "stock-fuzzy-painted-face-ripple-combined",
        "c781df35707df5282d2c9cefac0680d8d1d3f1415a6c31ca659266573ae053ca",
        "combined",
        "classic",
        "0",
        false,
    ),
    (
        "stock-fuzzy-painted-face-arachne-displacement",
        "e6515c9542973568c71eaf4501cab7e6c7b3517f590e8229381a1b0bea7e77cb",
        "displacement",
        "arachne",
        "0",
        false,
    ),
    (
        "stock-fuzzy-painted-face-arachne-extrusion",
        "30b059a9ab207b744d92cf54e5d409ec3793a0ec4a81cff92ebd8669b59c79b2",
        "extrusion",
        "arachne",
        "0",
        false,
    ),
    (
        "stock-fuzzy-painted-face-arachne-combined",
        "2d6167abe91849481427c3bae7be03a3841b7d03dbe037e5840a8f22df33c77d",
        "combined",
        "arachne",
        "0",
        false,
    ),
    (
        "stock-fuzzy-painted-thinwall-arachne",
        "6f16248980ab73aa94a10393347c3d1d776a3ff0f8c87e49ac737e0d3aa80c48",
        "displacement",
        "arachne",
        "0",
        true,
    ),
    (
        "stock-fuzzy-painted-face-arachne-spiral",
        "6e8181c2d6a99323f06899fa23b2f35cd26fd3149599b54743f174bdc2e9076e",
        "displacement",
        "arachne",
        "1",
        false,
    ),
    (
        "diagonal-prism-painted",
        "5f7bb0a06703c5f67c273f321aaa4034573a8d6bea7446d092381aa3e55ccb41",
        "displacement",
        "classic",
        "0",
        false,
    ),
    (
        "diagonal-prism-small-painted",
        "7288c86ce88e0a5e7c04edbc78309e763bfea5f4b3ea7e0d8417362a0052fe77",
        "displacement",
        "classic",
        "0",
        false,
    ),
];

pub(super) fn input(label: &str) -> Vec<u8> {
    fs::read(
        crate::runner::repo_root()
            .join("tests/parity/painted-fuzzy")
            .join(format!("{label}.3mf")),
    )
    .unwrap()
}

// Monofilament stock G-code need not emit T0; do not use the MMU tool counter.
// This is only an activity diagnostic; NativeCase compares complete ordered bytes.
pub(super) fn wall_activity(gcode: &str) -> Value {
    let mut relative = false;
    let mut role = "";
    let mut walls = Vec::new();
    for line in gcode.lines() {
        if let Some(value) = line.strip_prefix(";TYPE:") {
            role = value;
        }
        let mut words = line.split(';').next().unwrap().split_whitespace();
        match words.next() {
            Some("M83") => relative = true,
            Some("M82") => relative = false,
            Some("G1") if matches!(role, "Outer wall" | "Inner wall") => {
                let fields: Vec<_> = words.collect();
                if fields.iter().any(|word| word.starts_with(['X', 'Y']))
                    && fields
                        .iter()
                        .find_map(|word| word.strip_prefix('E'))
                        .is_some_and(|value| value.parse::<f64>().unwrap() > 0.0)
                {
                    assert!(relative, "stock witness must use relative extrusion");
                    walls.push(line);
                }
            }
            _ => {}
        }
    }
    assert!(!walls.is_empty(), "Native must extrude model walls with XY");
    json!({"positive_wall_XYE": walls.len(),
        "ordered_positive_wall_XYE_sha256": sha(walls.join("\n").as_bytes())})
}

// Thin-wall proof on Native bytes: an open (non-closed) outer/inner wall
// block above the first layer carrying Ripple-subdivided points. The bare
// open junction path has a handful of points; painted fuzzification of the
// open path samples it at fuzzy_skin_point_distance, so a qualifying block
// has far more points than the junctions of the unfuzzified line.
fn open_wall_proof(gcode: &str) -> Value {
    let mut blocks: Vec<(f64, Vec<(f64, f64)>)> = Vec::new();
    let mut current: Option<(f64, Vec<(f64, f64)>)> = None;
    let mut role = "";
    let mut layer_z = 0.0f64;
    let (mut x, mut y) = (0.0f64, 0.0f64);
    let word = |toks: &[&str], key: char| -> Option<f64> {
        toks.iter()
            .find(|t| t.starts_with(key) && t.len() > 1)
            .and_then(|t| t[1..].parse().ok())
    };
    for raw in gcode.lines() {
        let line = raw.trim();
        if let Some(z) = line.strip_prefix(";Z:") {
            if let Ok(v) = z.parse::<f64>() {
                layer_z = v;
            }
            if let Some(done) = current.take() {
                blocks.push(done);
            }
            continue;
        }
        if let Some(t) = line.strip_prefix(";TYPE:") {
            role = t.trim();
            if let Some(done) = current.take() {
                blocks.push(done);
            }
            continue;
        }
        if line.starts_with(';') {
            continue;
        }
        let code = line.split(';').next().unwrap_or("").trim();
        let toks: Vec<&str> = code.split_whitespace().collect();
        let Some(cmd) = toks.first().copied() else {
            continue;
        };
        let is_wall = matches!(role, "Outer wall" | "Inner wall");
        let extruding = cmd == "G1"
            && word(&toks, 'E').is_some_and(|e| e > 0.0)
            && (toks.iter().any(|t| t.starts_with('X')) || toks.iter().any(|t| t.starts_with('Y')));
        if !extruding {
            if (cmd == "G0" || cmd == "G1")
                && let Some(done) = current.take()
            {
                blocks.push(done);
            }
            if let Some(v) = word(&toks, 'X') {
                x = v;
            }
            if let Some(v) = word(&toks, 'Y') {
                y = v;
            }
            continue;
        }
        let start = (x, y);
        if let Some(v) = word(&toks, 'X') {
            x = v;
        }
        if let Some(v) = word(&toks, 'Y') {
            y = v;
        }
        if !is_wall {
            continue;
        }
        if current.is_none() {
            current = Some((layer_z, vec![start]));
        }
        current.as_mut().unwrap().1.push((x, y));
    }
    if let Some(done) = current.take() {
        blocks.push(done);
    }
    let open: Vec<&(f64, Vec<(f64, f64)>)> = blocks
        .iter()
        .filter(|(_, pts)| pts.len() >= 2 && pts[0] != *pts.last().unwrap())
        .filter(|(z, _)| *z >= 0.4)
        .collect();
    let max_points = open.iter().map(|(_, pts)| pts.len()).max().unwrap_or(0);
    assert!(
        !open.is_empty() && max_points >= 20,
        "Native thin-wall witness must carry non-closed, Ripple-subdivided wall blocks above the first layer (open={}, max_points={max_points})",
        open.len()
    );
    json!({"open_wall_blocks_above_first_layer": open.len(),
        "max_open_wall_block_points": max_points})
}

pub(super) fn assert_native(
    reference: &NativeCase,
    replay: &NativeCase,
    noise: &str,
    (mode, generator, spiral, thin): (&str, &str, &str, bool),
) -> Value {
    let mut observed = Vec::new();
    for native in [reference, replay] {
        for (key, value) in [
            ("wall_generator", generator),
            ("spiral_mode", spiral),
            ("fuzzy_skin", "none"),
            ("fuzzy_skin_noise_type", noise),
            ("fuzzy_skin_thickness", "0.2"),
            ("fuzzy_skin_point_distance", "0.3"),
            ("fuzzy_skin_first_layer", "0"),
            ("fuzzy_skin_mode", mode),
            ("fuzzy_skin_ripples_per_layer", "15"),
            ("fuzzy_skin_ripple_offset", "50%"),
            ("fuzzy_skin_layers_between_ripple_offset", "1"),
            ("use_relative_e_distances", "1"),
            ("filament_diameter", "1.75"),
            ("enable_support", "0"),
            ("enable_prime_tower", "0"),
            ("interlocking_beam", "0"),
            ("xy_hole_compensation", "0"),
            ("xy_contour_compensation", "0"),
            ("elefant_foot_compensation", "0.1"),
        ] {
            assert!(native.native.contains(&format!("; {key} = {value}\n")));
        }
        let mut activity = wall_activity(&native.native);
        if thin {
            activity["thinwall_open_proof"] = open_wall_proof(&native.native);
        }
        fs::write(
            native.root.join("native-activity.json"),
            serde_json::to_vec_pretty(&activity).unwrap(),
        )
        .unwrap();
        observed.push(activity);
    }
    assert_eq!(observed[0], observed[1], "Native wall activity replay");
    observed.remove(0)
}

#[test]
fn painted_fuzzy_native_preflight() {
    let mut qualified = Vec::new();
    let mut activities = Vec::new();
    for (label, digest, mode, generator, spiral, thin) in CASES {
        let project = input(label);
        let (reference, replay) = native_stream_case::qualify(
            ("painted-fuzzy-preflight", UPSTREAM),
            label,
            &project,
            digest,
            false,
        );
        activities.push(assert_native(
            &reference,
            &replay,
            "ripple",
            (mode, generator, spiral, thin),
        ));
        qualified.push(json!({"case":label,"input_sha256":sha(&project),
            "reference":reference.root,"replay":replay.root}));
    }
    assert_ne!(
        activities[0]["ordered_positive_wall_XYE_sha256"],
        activities[1]["ordered_positive_wall_XYE_sha256"],
        "Native painting must change positive model wall motion"
    );
    fs::write(
        crate::artifacts::root_from_env()
            .unwrap()
            .join("painted-fuzzy-preflight.json"),
        serde_json::to_vec_pretty(&qualified).unwrap(),
    )
    .unwrap();
}

fn check(index: usize) {
    let (label, digest, mode, generator, spiral, thin) = CASES[index];
    native_stream_case::check(
        ("painted-fuzzy", UPSTREAM),
        label,
        &input(label),
        digest,
        (false, move |reference, replay| {
            assert_native(reference, replay, "ripple", (mode, generator, spiral, thin));
        }),
    );
}

#[test]
fn painted_fuzzy_unpainted_control() {
    check(0);
}

#[test]
fn painted_fuzzy_painted_face() {
    check(1);
}

#[test]
fn painted_fuzzy_painted_face_ripple_extrusion() {
    check(2);
}

#[test]
fn painted_fuzzy_painted_face_ripple_combined() {
    check(3);
}

#[test]
fn painted_fuzzy_arachne_displacement() {
    check(4);
}

#[test]
fn painted_fuzzy_arachne_extrusion() {
    check(5);
}

#[test]
fn painted_fuzzy_arachne_combined() {
    check(6);
}

#[test]
fn painted_fuzzy_arachne_thinwall_open_path() {
    check(7);
}

#[test]
fn painted_fuzzy_arachne_spiral_vase() {
    check(8);
}

#[test]
fn painted_fuzzy_diagonal_prism() {
    check(9);
}

#[test]
fn painted_fuzzy_diagonal_prism_small() {
    check(10);
}
#[path = "painted_fuzzy_noise.rs"]
mod noise;

#[path = "painted_fuzzy_skin_order.rs"]
mod skin_order;
