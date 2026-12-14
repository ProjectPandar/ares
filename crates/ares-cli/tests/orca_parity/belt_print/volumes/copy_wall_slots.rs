use super::{
    super::{multi_filament::configure_filaments, rewrite_project},
    ACROSS, PLACEMENT_VOLUME, with_volumes,
};
use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn compare(project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt copies require Native OrcaSlicer");
        return;
    };
    NativeCase::slice_live_with_selector(&runner, project, "belt-copy-walls-", "1")
        .compare(ares_core::GenerationMetadata::default());
}

#[test]
fn applies_part_wall_count_to_both_copies_with_an_unused_second_slot() {
    let input = rewrite_project(&with_volumes(ACROSS, &[PLACEMENT_VOLUME]), |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config = serde_json::from_slice(&bytes).unwrap();
        configure_filaments(&mut config, 2);
        serde_json::to_vec(&config).unwrap()
    });
    compare(&input);
}

#[test]
fn applies_part_wall_count_to_both_copies_with_an_unused_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-wall-loops-slot2.3mf"
    ));
}
