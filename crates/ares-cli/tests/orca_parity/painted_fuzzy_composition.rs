//! PrintApply.cpp:1163-1250 / PrintObjectSlice.cpp:1443-1500,1705-1733 /
//! GCode.cpp:3655,5695-5779 at pinned `40ecc66f78`: painted fuzzy on
//! multi-volume objects, with plate custom G-codes, raft layers and
//! nonzero XY compensation. Success-required public cases; failure
//! inventory: painted-fuzzy-skin-spec.md.

use super::painted_fuzzy::{UPSTREAM, input, wall_activity};
use crate::runner::{native_api_cli::NativeCase, native_stream_case};
use serde_json::Value;
use std::fs;

// (label, input sha256, xy contour, xy hole, raft layers, pause, raft types)
type Case = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    bool,
    bool,
);
const CASES: [Case; 8] = [
    (
        "stock-fuzzy-painted-holed-control",
        "0edef3c5958cae9a51b7cffcaf475096a03505780f607db6c069c75ab05edc97",
        "0",
        "0",
        "0",
        false,
        false,
    ),
    (
        "stock-fuzzy-painted-two-model-parts",
        "8cc1e7816655b3d75dd9518367921dd104e3911cbf16ed7faa9329cb5bb2f4e8",
        "0",
        "0",
        "0",
        false,
        false,
    ),
    (
        "stock-fuzzy-painted-modifier-fuzzy-settings",
        "fe91f8268f56c705b85f120b62e6f89223710cf612d381591e2aacd77331a34a",
        "0",
        "0",
        "0",
        false,
        false,
    ),
    (
        "stock-fuzzy-painted-negative-volume",
        "79aaa8661fea0fb12bd9dedc9f50ff40087d7561a38479e5688f1517d52bdd06",
        "0",
        "0",
        "0",
        false,
        false,
    ),
    (
        "stock-fuzzy-painted-custom-gcode-pause",
        "8869525e02719b5603c0a6fefa9f1ad03a31ab57324c1e62648a75fc8ff90049",
        "0",
        "0",
        "0",
        true,
        false,
    ),
    (
        "stock-fuzzy-painted-raft",
        "d7a71e1df03ff70902c53b43e198f719b92d722e8a60fd41f482976621b4f329",
        "0",
        "0",
        "2",
        false,
        true,
    ),
    (
        "stock-fuzzy-painted-xy-contour-compensation",
        "555554aea8a810f958716ecf8fc621950b316bea9dcf8acffd7bd850a831ab14",
        "0.15",
        "0",
        "0",
        false,
        false,
    ),
    (
        "stock-fuzzy-painted-holed-xy-hole-compensation",
        "c52811f61d54e022b15633bd07218684ccd184f809a0bfa3428cfc29884c39c8",
        "0",
        "0.15",
        "0",
        false,
        false,
    ),
];

fn assert_native(reference: &NativeCase, replay: &NativeCase, case: Case) -> Value {
    let (_, _, contour, hole, raft, pause, raft_types) = case;
    let mut observed = Vec::new();
    for native in [reference, replay] {
        for (key, value) in [
            ("wall_generator", "classic"),
            ("fuzzy_skin", "none"),
            ("fuzzy_skin_noise_type", "ripple"),
            ("fuzzy_skin_thickness", "0.2"),
            ("fuzzy_skin_point_distance", "0.3"),
            ("fuzzy_skin_first_layer", "0"),
            ("fuzzy_skin_mode", "displacement"),
            ("fuzzy_skin_ripples_per_layer", "15"),
            ("fuzzy_skin_ripple_offset", "50%"),
            ("fuzzy_skin_layers_between_ripple_offset", "1"),
            ("use_relative_e_distances", "1"),
            ("filament_diameter", "1.75"),
            ("enable_support", "0"),
            ("enable_prime_tower", "0"),
            ("interlocking_beam", "0"),
            ("xy_contour_compensation", contour),
            ("xy_hole_compensation", hole),
            ("raft_layers", raft),
            ("elefant_foot_compensation", "0.1"),
        ] {
            assert!(native.native.contains(&format!("; {key} = {value}\n")));
        }
        if pause {
            assert!(native.native.contains(";PAUSE_PRINT\nM25\n"));
        }
        if raft_types {
            assert!(native.native.contains(";TYPE:Support interface\n"));
            assert!(native.native.contains("; max_z_height: 10.60\n"));
        }
        let activity = wall_activity(&native.native);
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

fn check(index: usize) {
    let case = CASES[index];
    let (label, digest) = (case.0, case.1);
    native_stream_case::check(
        ("painted-fuzzy", UPSTREAM),
        label,
        &input(label),
        digest,
        (false, move |reference, replay| {
            assert_native(reference, replay, case);
        }),
    );
}

#[test]
fn painted_fuzzy_native_preflight_composition() {
    for case in CASES {
        let (label, digest) = (case.0, case.1);
        let project = input(label);
        let (reference, replay) = native_stream_case::qualify(
            ("painted-fuzzy-preflight", UPSTREAM),
            label,
            &project,
            digest,
            false,
        );
        assert_native(&reference, &replay, case);
    }
}

#[test]
fn painted_fuzzy_holed_control() {
    check(0);
}

#[test]
fn painted_fuzzy_two_model_parts_both_painted() {
    check(1);
}

#[test]
fn painted_fuzzy_modifier_changes_fuzzy_settings() {
    check(2);
}

#[test]
fn painted_fuzzy_negative_volume() {
    check(3);
}

#[test]
fn painted_fuzzy_custom_gcode_pause() {
    check(4);
}

#[test]
fn painted_fuzzy_raft_layers() {
    check(5);
}

#[test]
fn painted_fuzzy_xy_contour_compensation() {
    check(6);
}

#[test]
fn painted_fuzzy_xy_hole_compensation_holed_part() {
    check(7);
}
