//! Reference values from the original
//! `OrcaSlicer/src/libslic3r/FilamentMixer.cpp` `sample_gradient_curve` (pin
//! `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), sampled at every 16th of the
//! 257 points `t = i / 256`. The program and build/run command are in
//! `tools/chain-probe/mixed-gradient-reference.cpp`:
//!   g++ -std=c++17 -Wno-alloc-size-larger-than -ffunction-sections -fdata-sections \
//!     -I <libslic3r_version dir> -I OrcaSlicer/src -I OrcaSlicer/src/libslic3r \
//!     -I OrcaSlicer/src/libslic3r/Utils -I OrcaSlicer/deps_src \
//!     -I <boost>/include -I <eigen>/include/eigen3 -I <cereal>/include -I <tbb>/include \
//!     tools/chain-probe/mixed-gradient-reference.cpp OrcaSlicer/src/libslic3r/FilamentMixer.cpp \
//!     -Wl,--gc-sections -o /tmp/mixed-gradient-reference && /tmp/mixed-gradient-reference

use ares_core::mixed_gradient_preview;

const RANGE_VALUES: [f64; 17] = [
    0.200000002980232,
    0.237500003539026,
    0.275000004097819,
    0.312500004656613,
    0.350000005215406,
    0.387500005774200,
    0.425000006332994,
    0.462500006891787,
    0.500000007450581,
    0.537500008009374,
    0.575000008568168,
    0.612500009126961,
    0.650000009685755,
    0.687500010244548,
    0.725000010803342,
    0.762500011362135,
    0.800000011920929,
];

const CUSTOM_VALUES: [f64; 17] = [
    0.150000000000000,
    0.200000000000000,
    0.250000000000000,
    0.300000000000000,
    0.350000000000000,
    0.401367187500000,
    0.454687500000000,
    0.508789062500000,
    0.562500000000000,
    0.614648437500000,
    0.664062500000000,
    0.709570312500000,
    0.750000000000000,
    0.782031250000000,
    0.806250000000000,
    0.827343750000000,
    0.850000000000000,
];

const TANGENT_VALUES: [f64; 17] = [
    0.150000000000000,
    0.171875000000000,
    0.225000000000000,
    0.290625000000000,
    0.350000000000000,
    0.402050781250000,
    0.457031250000000,
    0.513183593750000,
    0.568750000000000,
    0.621972656250000,
    0.671093750000000,
    0.714355468750000,
    0.750000000000000,
    0.748046875000000,
    0.784375000000000,
    0.828515625000000,
    0.850000000000000,
];

fn assert_samples(range: &str, curve: &str, expected: &[f64; 17]) {
    let preview = mixed_gradient_preview(range, curve);
    assert_eq!(preview.samples.len(), 257);
    for (index, &value) in expected.iter().enumerate() {
        let actual = preview.samples[index * 16];
        assert!(
            (actual - value).abs() < 1e-11,
            "sample {}: {actual} != {value}",
            index * 16
        );
    }
}

#[test]
fn range_only_falls_back_to_the_linear_anchors_and_matches_the_original_samples() {
    let preview = mixed_gradient_preview("0.2,0.8", "");
    assert_eq!(
        preview.anchors,
        vec![[0.0, f64::from(0.2f32)], [1.0, f64::from(0.8f32)]]
    );
    assert_samples("0.2,0.8", "", &RANGE_VALUES);
}

#[test]
fn custom_curve_without_tangents_matches_the_original_samples() {
    let preview = mixed_gradient_preview("0.1,0.9", "0,0.15|0.25,0.35|0.75,0.75|1,0.85");
    assert_eq!(
        preview.anchors,
        vec![[0.0, 0.15], [0.25, 0.35], [0.75, 0.75], [1.0, 0.85]]
    );
    assert_samples(
        "0.1,0.9",
        "0,0.15|0.25,0.35|0.75,0.75|1,0.85",
        &CUSTOM_VALUES,
    );
}

#[test]
fn custom_curve_with_tangents_matches_the_original_samples() {
    let curve = "0,0.15,-1,0|0.25,0.35,0.8,0.8|0.75,0.75,0.5,-0.5|1,0.85,0,1";
    let preview = mixed_gradient_preview("0.1,0.9", curve);
    assert_eq!(
        preview.anchors,
        vec![[0.0, 0.15], [0.25, 0.35], [0.75, 0.75], [1.0, 0.85]]
    );
    assert_samples("0.1,0.9", curve, &TANGENT_VALUES);
}
