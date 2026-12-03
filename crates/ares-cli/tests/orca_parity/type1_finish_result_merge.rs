use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn check(project: &[u8], name: &str, inspect: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, name);
    assert!(case.native.contains("; CP TOOLCHANGE END\n"));
    inspect(&case.native);
    case.compare(GenerationMetadata::default());
}

#[test]
fn smooth_tower_omits_comment_only_finish_before_departure() {
    check(
        include_bytes!("../../../../tests/parity/type1-finish-result-merge/smooth.3mf"),
        "type1-smooth-empty-finish-",
        |_| {},
    );
}

#[test]
fn traditional_tower_keeps_the_finish_path() {
    check(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/two-categories.3mf"),
        "type1-traditional-finish-",
        |_| {},
    );
}

#[test]
fn smooth_tower_merges_finish_extrusions_before_departure() {
    check(
        include_bytes!("../../../../tests/parity/type1-finish-result-merge/smooth-with-finish.3mf"),
        "type1-smooth-extruded-finish-",
        |native| {
            let finish_moves = native
                .split("; CP TOOLCHANGE END\n")
                .skip(1)
                .filter_map(|after_change| {
                    let (before_wipe, _) = after_change.split_once("; WIPE_START\n")?;
                    let (_, finish) = before_wipe.split_once("; WIPE_TOWER_START\n")?;
                    let (command_lines, _) = finish.split_once("; WIPE_TOWER_END\n")?;
                    Some(command_lines)
                })
                .flat_map(str::lines);
            assert!(
                finish_moves.into_iter().any(|line| {
                    let mut words = line.split_ascii_whitespace();
                    matches!(words.next(), Some("G1" | "G2" | "G3"))
                        && words.any(|word| word.starts_with('E'))
                }),
                "Native emits a finish extrusion after a toolchange and before the departure wipe"
            );
        },
    );
}
