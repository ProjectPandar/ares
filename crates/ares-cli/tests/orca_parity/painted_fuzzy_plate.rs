//! PrintApply.cpp:1053-1090,1224-1250 / PrintObjectSlice.cpp:1421-1436 at
//! pinned `40ecc66f78`: per-object painted fuzzy registration and
//! segmentation on multi-object and multi-instance plates. Success-required
//! public cases; failure inventory: painted-fuzzy-skin-spec.md.

use super::painted_fuzzy::{UPSTREAM, assert_native, input};
use crate::runner::native_stream_case;

// (label, input sha256)
const CASES: [(&str, &str); 3] = [
    (
        "stock-fuzzy-painted-two-objects",
        "f3dab23352dcdedb3ed4ade05d018118e72947eb2107a192545d53f6d3a4ef5e",
    ),
    (
        "stock-fuzzy-painted-two-objects-both-different",
        "adadc6e2053d73f146875bd558cc4773a8dfb84dcfa5d305822a63fc6e74c350",
    ),
    (
        "stock-fuzzy-painted-two-instances",
        "46daacea0907ede043cdc6ca206c93336b607760a5835d109ee843405b647362",
    ),
];

fn check(index: usize) {
    let (label, digest) = CASES[index];
    native_stream_case::check(
        ("painted-fuzzy", UPSTREAM),
        label,
        &input(label),
        digest,
        (false, move |reference, replay| {
            assert_native(
                reference,
                replay,
                "ripple",
                ("displacement", "classic", "0", false),
            );
        }),
    );
}

#[test]
fn painted_fuzzy_native_preflight_plate() {
    for (label, digest) in CASES {
        let project = input(label);
        let (reference, replay) = native_stream_case::qualify(
            ("painted-fuzzy-preflight", UPSTREAM),
            label,
            &project,
            digest,
            false,
        );
        assert_native(
            &reference,
            &replay,
            "ripple",
            ("displacement", "classic", "0", false),
        );
    }
}

#[test]
fn painted_fuzzy_two_objects_one_painted() {
    check(0);
}

#[test]
fn painted_fuzzy_two_objects_both_painted_different_settings() {
    check(1);
}

#[test]
fn painted_fuzzy_two_instances() {
    check(2);
}
