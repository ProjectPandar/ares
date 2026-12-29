use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

#[test]
fn by_object_copies_start_with_the_previous_copys_last_tool() {
    for (label, project) in [
        (
            "xplorer-two-raft",
            &include_bytes!("../../../../tests/parity/by-object-wipe-tower/xplorer-two-raft.3mf")[..],
        ),
        (
            "mytoolchanger-two-raft",
            &include_bytes!(
                "../../../../tests/parity/by-object-wipe-tower/mytoolchanger-two-raft.3mf"
            )[..],
        ),
        (
            "xplorer-two",
            &include_bytes!("../../../../tests/parity/by-object-wipe-tower/xplorer-two.3mf")[..],
        ),
        (
            "mytoolchanger-two",
            &include_bytes!("../../../../tests/parity/by-object-wipe-tower/mytoolchanger-two.3mf")
                [..],
        ),
        (
            "enabled-two-objects",
            &include_bytes!(
                "../../../../tests/parity/by-object-wipe-tower/enabled-two-objects.3mf"
            )[..],
        ),
        (
            "ordinary-by-object-tower",
            &include_bytes!(
                "../../../../tests/parity/by-object-filament-header/ordinary-by-object-tower.3mf"
            )[..],
        ),
        (
            "ordinary-by-object-no-tower",
            &include_bytes!(
                "../../../../tests/parity/by-object-filament-header/ordinary-by-object-no-tower.3mf"
            )[..],
        ),
        (
            "filament-group-by-object",
            &include_bytes!("../../../../tests/parity/filament-group-sequential/by-object.3mf")[..],
        ),
    ] {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let case = NativeCase::slice(
            &runner,
            project,
            &format!("by-object-copy-tool-order-{label}-"),
        );
        case.compare(GenerationMetadata::default());
    }
}
