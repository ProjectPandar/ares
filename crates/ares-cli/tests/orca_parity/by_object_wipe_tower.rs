use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn slice_and_compare(project: &[u8], label: &str) -> String {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return String::new();
    };
    let case = NativeCase::slice(&runner, project, label);
    case.compare(GenerationMetadata::default());
    case.native
}

#[test]
fn by_object_copies_of_one_colourful_object_print_together_with_tower() {
    for label in ["xplorer-two", "mytoolchanger-two"] {
        let project: &[u8] = match label {
            "xplorer-two" => {
                &include_bytes!("../../../../tests/parity/by-object-wipe-tower/xplorer-two.3mf")[..]
            }
            "mytoolchanger-two" => &include_bytes!(
                "../../../../tests/parity/by-object-wipe-tower/mytoolchanger-two.3mf"
            )[..],
            _ => unreachable!(),
        };
        let native = slice_and_compare(project, &format!("by-object-tower-copies-{label}-"));
        if native.is_empty() {
            return;
        }
        assert!(
            native.contains("TYPE:Prime tower")
                || native.contains("; CP TOOLCHANGE START\n")
                || native.contains("; WIPE_TOWER_START\n"),
            "{label}: expected a wipe tower in {native:.60}"
        );
    }
}

#[test]
fn by_object_timelapse_ignores_the_unused_tower_and_lists_no_printed_objects() {
    for (label, project) in [
        (
            "xplorer-near",
            &include_bytes!("../../../../tests/parity/by-object-wipe-tower/xplorer-near.3mf")[..],
        ),
        (
            "mytoolchanger-near",
            &include_bytes!("../../../../tests/parity/by-object-wipe-tower/mytoolchanger-near.3mf")
                [..],
        ),
    ] {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let case =
            NativeCase::slice_live(&runner, project, &format!("by-object-timelapse-{label}-"));
        let positions: Vec<_> = case
            .native
            .lines()
            .filter(|line| line.starts_with("; TIMELAPSE_SAFE x="))
            .collect();
        assert_eq!(positions.len(), 50, "{label}");
        let expected = if label == "xplorer-near" {
            "; TIMELAPSE_SAFE x=10 y=0 ok=true"
        } else {
            "; TIMELAPSE_SAFE x=0 y=0 ok=false"
        };
        assert!(
            positions.iter().all(|line| *line == expected),
            "{label}: {:?}",
            positions[0]
        );
        case.compare(GenerationMetadata::default());
    }
}

#[test]
fn by_object_ignores_saved_custom_filament_change_and_tower() {
    let native = slice_and_compare(
        include_bytes!(
            "../../../../tests/parity/by-object-wipe-tower/x1c-cube-tool-change-after-delete-2-gui-by-object.3mf"
        ),
        "by-object-saved-custom-change-",
    );
    if native.is_empty() {
        return;
    }
    assert!(native.contains("; filament: 1\n"));
    assert!(!native.contains("; filament: 1,2\n"));
    assert!(!native.contains("; WIPE_TOWER_START\n"));
}
