//! PrintObjectSlice.cpp:1403-1436 / PrintConfig.cpp:10481-10510 at pinned
//! `40ecc66f78`: painted fuzzy with multiple filament diameters, a prime
//! tower, MMU facets and the interlocking beam. Success-required public
//! cases; failure inventory: painted-fuzzy-skin-spec.md.

use super::painted_fuzzy::{UPSTREAM, input};
use crate::runner::{native_api_cli::NativeCase, native_stream_case};

// (label, input sha256, enable_prime_tower, interlocking_beam)
const CASES: [(&str, &str, &str, &str); 5] = [
    (
        "stock-fuzzy-painted-prism-two-diameters",
        "dc54a4f7e27e4e1fc1b0983777f57a64592e4ac0f6c191b5e4368d46da866bd4",
        "0",
        "0",
    ),
    (
        "stock-fuzzy-painted-prime-tower-two-filaments",
        "2f10de58d730a6417cd5657797a4cab24f6b83349cc82c907d16656a8d903acf",
        "1",
        "0",
    ),
    (
        "stock-fuzzy-painted-prism-mmu-fuzzy",
        "2dd6430f617dfa762813837dfd342238269b12e6fd4a09fdd2fbefbfc3249f42",
        "0",
        "0",
    ),
    (
        "stock-fuzzy-painted-prism-beam-mmu",
        "bfac28e35894bbb2462ed672e0a1667962fa62a55debd89ea99e9db2c6d2358c",
        "0",
        "1",
    ),
    (
        "stock-fuzzy-painted-prism-prime-tower-mmu",
        "a4891b44eb6baf3575aa49300a5828795335a7c39a231ff4d62b0f522f2a9950",
        "1",
        "0",
    ),
];

fn assert_native_multifilament(
    reference: &NativeCase,
    replay: &NativeCase,
    (tower, beam): (&str, &str),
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
            ("filament_diameter", "1.75,2.85"),
            ("enable_support", "0"),
            ("enable_prime_tower", tower),
            ("interlocking_beam", beam),
            ("xy_hole_compensation", "0"),
            ("xy_contour_compensation", "0"),
            ("elefant_foot_compensation", "0.1"),
        ] {
            assert!(native.native.contains(&format!("; {key} = {value}\n")));
        }
    }
}

fn check(index: usize) {
    let (label, digest, tower, beam) = CASES[index];
    native_stream_case::check(
        ("painted-fuzzy", UPSTREAM),
        label,
        &input(label),
        digest,
        (false, move |reference, replay| {
            assert_native_multifilament(reference, replay, (tower, beam));
        }),
    );
}

#[test]
fn painted_fuzzy_native_preflight_multifilament() {
    for (label, digest, tower, beam) in CASES {
        let project = input(label);
        let (reference, replay) = native_stream_case::qualify(
            ("painted-fuzzy-preflight", UPSTREAM),
            label,
            &project,
            digest,
            false,
        );
        assert_native_multifilament(&reference, &replay, (tower, beam));
    }
}

#[test]
fn painted_fuzzy_prism_two_diameters() {
    check(0);
}

#[test]
fn painted_fuzzy_prime_tower_two_filaments() {
    check(1);
}

#[test]
fn painted_fuzzy_prism_mmu_facets_and_fuzzy_paint() {
    check(2);
}

#[test]
fn painted_fuzzy_prism_beam_and_mmu_facets() {
    check(3);
}

#[test]
fn painted_fuzzy_prism_diameter_prime_tower_and_mmu_facets() {
    check(4);
}
