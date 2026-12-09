//! `GCode/WipeTower.cpp:2001,4356–4399`: Type1 skip-point first-line detour.
//! `GCode.cpp:1226–1227,1448–1450,1513–1538`: effective return predicate.

use crate::runner::native_stream_case;

const UPSTREAM: &[&str] = &[
    "GCode/WipeTower.cpp:2001,4356–4399",
    "GCode.cpp:1226–1227,1448–1450,1513–1538",
];

#[test]
fn skip_points_first_wipe_line_matches_native() {
    native_stream_case::check(
        ("bbl-type1-tower", UPSTREAM),
        "support-caps-equal-temp-skip-points",
        include_bytes!(
            "../../../../tests/parity/bbl-type1-tower/support-caps-equal-temp-skip-points.3mf"
        ),
        "94f548c052cae3ee71a5d64327071c7a218df3e261eef34218a5e9f3051ce4be",
        (false, |_, _| {}),
    );
}

#[test]
fn skip_points_disabled_equal_temperature_control_matches_native() {
    native_stream_case::check(
        ("bbl-type1-tower", UPSTREAM),
        "support-caps-equal-temp-skip-points-disabled",
        include_bytes!("../../../../tests/parity/bbl-type1-tower/support-caps-equal-temp.3mf"),
        "f65be6c6f68421105153e097accb37a9a9df49c8646bb47b63018669d33f9597",
        (false, |_, _| {}),
    );
}

#[test]
fn short_support_tower_matches_native() {
    native_stream_case::check(
        ("bbl-type1-tower", UPSTREAM),
        "support-short-skip-points-control",
        include_bytes!("../../../../tests/parity/bbl-type1-tower/support-short.3mf"),
        "41e99a69ada93e5f0e4ce7aaf494536c4f1ce593c0c3ceb8c650627529f8475e",
        (false, |_, _| {}),
    );
}
