use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

#[test]
fn capped_mixed_sublayers_use_emitted_flow_for_overhang_speed() {
    compare(
        "fixed-off",
        include_bytes!("../../../../tests/parity/mixed-overhang-reference-flow/fixed-off.3mf"),
        true,
        &[
            "G1 F9000\nG1 X134 Y127.855 E.01418\n",
            "G1 F14340\nG1 X134.855 Y127.815 E.01352\n",
        ],
    );
}

#[test]
fn mixed_sublayers_match_with_overhang_speed_disabled() {
    compare(
        "overhang-speed-off",
        include_bytes!(
            "../../../../tests/parity/mixed-overhang-reference-flow/overhang-speed-off.3mf"
        ),
        true,
        &[],
    );
}

#[test]
fn mixed_sublayers_match_with_nonbinding_volumetric_caps() {
    compare(
        "volumetric-cap-lifted",
        include_bytes!(
            "../../../../tests/parity/mixed-overhang-reference-flow/volumetric-cap-lifted.3mf"
        ),
        true,
        &[],
    );
}

#[test]
fn whole_layers_match_with_mixed_sublayers_disabled() {
    compare(
        "mixed-sublayer-off",
        include_bytes!(
            "../../../../tests/parity/mixed-overhang-reference-flow/mixed-sublayer-off.3mf"
        ),
        false,
        &[],
    );
}

fn compare(label: &str, project: &[u8], split: bool, feed_moves: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, &format!("mixed-overhang-{label}-"));
    let (_, layer) = case.native.split_once("; Z_HEIGHT: 5.6\n").unwrap();
    let (layer, _) = layer.split_once("; CHANGE_LAYER\n").unwrap();
    assert!(layer.contains("; FEATURE: Inner wall\n"));
    assert_eq!(layer.contains("; LAYER_HEIGHT: 0.1\n"), split);
    if !split {
        assert!(layer.contains("; LAYER_HEIGHT: 0.2\n"));
    }
    for feed_move in feed_moves {
        assert_eq!(layer.matches(feed_move).count(), 2);
    }
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
