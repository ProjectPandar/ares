//! Classic painted fuzzy-skin noise draws from the thread-local stream:
//! official repeats differ, while the seeded reference fixes the stream. Both
//! fixtures must match the seeded oracle byte for byte.

use crate::{
    golden,
    runner::{
        OrcaRunner, native_api_cli::NativeCase, native_stream_case, official_reference_enabled,
        seeded_reference_enabled,
    },
};

const CASES: [(&str, &[u8], &str); 2] = [
    (
        "painted-fuzzy-skin-order-minimal",
        include_bytes!("../../../../tests/parity/painted-fuzzy-skin-order/minimal.3mf"),
        "a324f70893d7669b8554533a468527af916706a40b5cec8c2b09165652bbabfe",
    ),
    (
        "painted-fuzzy-skin-order-whole-side",
        include_bytes!("../../../../tests/parity/painted-fuzzy-skin-order/whole-side.3mf"),
        "b190ec063941f86ddb14b637b5e98d437ae1962dd3b6aa027b0e99e8fd02221a",
    ),
];

fn check_seeded(index: usize) {
    if !seeded_reference_enabled() {
        return;
    }
    let (label, project, digest) = CASES[index];
    native_stream_case::check(
        (
            "painted-fuzzy-skin-order",
            &[
                "PrintObjectSlice.cpp:1233-1340 apply_fuzzy_skin_segmentation",
                "Feature/FuzzySkin/FuzzySkin.cpp:307-355 fuzzy_polyline",
                "Feature/FuzzySkin/FuzzySkin.cpp:685-814 apply_fuzzy_skin",
            ],
        ),
        label,
        project,
        digest,
        (false, |_, _| {}),
    );
}

#[test]
fn painted_fuzzy_skin_order_minimal_seeded_bytes() {
    check_seeded(0);
}

#[test]
fn painted_fuzzy_skin_order_whole_side_seeded_bytes() {
    check_seeded(1);
}

#[test]
fn official_painted_fuzzy_skin_order_is_nondeterministic() {
    if !official_reference_enabled() {
        return;
    }
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, project, _) in CASES {
        let first = NativeCase::slice_live(&runner, project, &format!("{label}-official-1-"));
        let second = NativeCase::slice_live(&runner, project, &format!("{label}-official-2-"));
        let normalized = |case: &NativeCase| {
            golden::normalize_one_generator_line(
                case.native.as_bytes(),
                golden::GeneratorKind::Orca,
            )
            .unwrap()
        };
        assert!(
            golden::first_difference(&normalized(&first), &normalized(&second)).is_some(),
            "official classic fuzzy noise was expected nondeterministic for {label}"
        );
    }
}
