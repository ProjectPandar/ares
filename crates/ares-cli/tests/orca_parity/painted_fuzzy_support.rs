//! Support/SupportMaterial.hpp:30, Support/SupportMaterial.cpp:1407,1525-1540,
//! Support/TreeSupport.cpp:905,923 at pinned `40ecc66f78`: painted fuzzy
//! with enabled or enforced support, support enforcer/blocker volumes and
//! painted support facets. Success-required public cases; failure
//! inventory: painted-fuzzy-skin-spec.md.

use super::painted_fuzzy::{UPSTREAM, input};
use crate::runner::{native_api_cli::NativeCase, native_stream_case};

// (label, input sha256, enable_support, support_type, enforce_support_layers)
const CASES: [(&str, &str, &str, &str, &str); 11] = [
    (
        "stock-fuzzy-painted-support-control",
        "585998b2f7630d229125f65f45db33fe444391a20f72a855472fdbb34c13d124",
        "0",
        "normal(auto)",
        "0",
    ),
    (
        "stock-fuzzy-painted-support-normal",
        "2401d1fd6233488c14328d1e00442a438dae880f2382ae7a431c5c654165d0b7",
        "1",
        "normal(auto)",
        "0",
    ),
    (
        "stock-fuzzy-painted-support-tree",
        "8c9aaca51f07f1ddbc9675ffffe366dceaf02a8475caf3e67f7038777611419c",
        "1",
        "tree(auto)",
        "0",
    ),
    (
        "stock-fuzzy-painted-support-enforced",
        "860608b67518c15825ec897bc1ba48bc8ae870b4988a4e4f7b40885c52323ec6",
        "1",
        "normal(auto)",
        "3",
    ),
    (
        "stock-fuzzy-painted-support-enforce-only",
        "5d1f974787600e007d725ed4848edf0bad16bdcadc4eafde60adb2df00f2afa9",
        "0",
        "normal(auto)",
        "3",
    ),
    (
        "stock-fuzzy-painted-support-enforce-branch",
        "e33fdc0e56a42ab32e9520aceba5337fe49d930c9dc917d709edcf80f4733141",
        "1",
        "normal(auto)",
        "60",
    ),
    (
        "stock-fuzzy-painted-support-enforce-branch-control",
        "3346b23e8c4ca7db0bb31b75e5bf62bec4c30bf37153a040127d6e3d9129b699",
        "1",
        "normal(auto)",
        "0",
    ),
    (
        "stock-fuzzy-painted-support-volume-enforcer",
        "98cf8a93cc1d34b17187f4db9be3abe045aa9b49081af7f81b76607408efd98a",
        "1",
        "normal(manual)",
        "0",
    ),
    (
        "stock-fuzzy-painted-support-volume-blocker",
        "aa5493c6d46a9f99a47c9fc37bb9daea866bb68b8eb24d8fe8bcfa85c8f4ef42",
        "1",
        "normal(auto)",
        "0",
    ),
    (
        "stock-fuzzy-painted-support-painted-enforcer",
        "56835d7993d086a14616c74e6064fe54505578fe96224cc26a987eef2c81ab57",
        "1",
        "normal(manual)",
        "0",
    ),
    (
        "stock-fuzzy-painted-support-painted-blocker",
        "cabc3f731e85792189c2be3dbb2f2e9a878a949544ca41f2021ffd1b90810006",
        "1",
        "normal(auto)",
        "0",
    ),
];

fn assert_native_support(
    reference: &NativeCase,
    replay: &NativeCase,
    (enable, support_type, enforce): (&str, &str, &str),
) {
    for native in [reference, replay] {
        for (key, value) in [
            ("wall_generator", "classic"),
            ("spiral_mode", "0"),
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
            ("enable_support", enable),
            ("support_type", support_type),
            ("enforce_support_layers", enforce),
            ("independent_support_layer_height", "0"),
            ("enable_prime_tower", "0"),
        ] {
            assert!(native.native.contains(&format!("; {key} = {value}\n")));
        }
    }
}

fn motion_lines(native: &str) -> Vec<&str> {
    native
        .lines()
        .filter(|line| !line.starts_with(';'))
        .collect()
}

fn check(index: usize) {
    let (label, digest, enable, support_type, enforce) = CASES[index];
    native_stream_case::check(
        ("painted-fuzzy", UPSTREAM),
        label,
        &input(label),
        digest,
        (false, move |reference, replay| {
            assert_native_support(reference, replay, (enable, support_type, enforce));
        }),
    );
}

#[test]
fn painted_fuzzy_support_native_preflight() {
    let mut references = Vec::new();
    for (label, digest, enable, support_type, enforce) in CASES {
        let project = input(label);
        let (reference, replay) = native_stream_case::qualify(
            ("painted-fuzzy-preflight", UPSTREAM),
            label,
            &project,
            digest,
            false,
        );
        assert_native_support(&reference, &replay, (enable, support_type, enforce));
        references.push(reference);
    }
    assert_ne!(
        motion_lines(&references[5].native),
        motion_lines(&references[6].native),
        "Native enforced-layers motion must differ from the unenforced \
         control on the shallow slope"
    );
}

#[test]
fn painted_fuzzy_support_off_control() {
    check(0);
}

#[test]
fn painted_fuzzy_support_normal() {
    check(1);
}

#[test]
fn painted_fuzzy_support_tree() {
    check(2);
}

#[test]
fn painted_fuzzy_support_enforced_layers() {
    check(3);
}

#[test]
fn painted_fuzzy_support_enforce_only() {
    check(4);
}

#[test]
fn painted_fuzzy_support_enforce_branch() {
    check(5);
}

#[test]
fn painted_fuzzy_support_enforce_branch_control() {
    check(6);
}

#[test]
fn painted_fuzzy_support_enforcer_volume() {
    check(7);
}

#[test]
fn painted_fuzzy_support_blocker_volume() {
    check(8);
}

#[test]
fn painted_fuzzy_support_enforcer_paint() {
    check(9);
}

#[test]
fn painted_fuzzy_support_blocker_paint() {
    check(10);
}
