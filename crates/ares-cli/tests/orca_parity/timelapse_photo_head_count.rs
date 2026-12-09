use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn compare(project: &[u8], label: &str, expected_heads: &[&str], tower_blocks: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    let mut current = "";
    let mut heads = Vec::new();
    for line in case.native.lines() {
        match line {
            "T0" | "T1" => current = line,
            line if line.starts_with("; J1_TIMELAPSE ") => heads.push(current),
            _ => {}
        }
    }
    assert_eq!(heads, expected_heads);
    assert_eq!(
        case.native.matches("\n; CP TOOLCHANGE START\n").count(),
        tower_blocks
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn more_layers_on_first_head_selects_it_without_tower() {
    compare(
        include_bytes!(
            "../../../../tests/parity/timelapse-photo-head-count/left-tall-off-marker.3mf"
        ),
        "j1-photo-head-left-off-",
        &["T0", "T0"],
        0,
    );
}

#[test]
fn more_layers_on_first_head_selects_it_with_tower() {
    compare(
        include_bytes!(
            "../../../../tests/parity/timelapse-photo-head-count/left-tall-on-marker.3mf"
        ),
        "j1-photo-head-left-on-",
        &["T0", "T0"],
        3,
    );
}

#[test]
fn empty_template_emits_no_snapshot() {
    compare(
        include_bytes!(
            "../../../../tests/parity/timelapse-photo-head-count/left-tall-off-empty.3mf"
        ),
        "j1-photo-head-empty-",
        &[],
        0,
    );
}

#[test]
fn more_layers_on_second_head_selects_it() {
    compare(
        include_bytes!(
            "../../../../tests/parity/timelapse-photo-head-count/right-tall-off-marker.3mf"
        ),
        "j1-photo-head-right-",
        &["T1", "T1"],
        0,
    );
}

#[test]
fn equal_layer_use_selects_the_higher_head() {
    compare(
        include_bytes!(
            "../../../../tests/parity/timelapse-photo-head-count/equal-one-layer-off-marker.3mf"
        ),
        "j1-photo-head-tie-",
        &["T1"],
        0,
    );
}
