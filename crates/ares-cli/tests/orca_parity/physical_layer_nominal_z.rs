use crate::runner::native_stream_case;

const DIFFERENT_HEIGHTS: &[u8] =
    include_bytes!("../../../../tests/parity/physical-layer-nominal-z/different-heights.3mf");
const EQUAL_HEIGHTS: &[u8] =
    include_bytes!("../../../../tests/parity/physical-layer-nominal-z/equal-heights.3mf");

fn compare(project: &[u8], sha: &str, label: &str) {
    native_stream_case::check(
        (
            "physical-layer-nominal-z",
            &[
                "GCode.cpp::collect_layers_to_print:2533–2547",
                "GCode.cpp::process_layer:6610–6644,6732",
                "GCode.cpp::change_layer:8465,8483–8484",
                "GCodeWriter.cpp::will_move_z:1279–1293",
            ],
        ),
        label,
        project,
        sha,
        (true, |reference, replay| {
            for native in [&reference.native, &replay.native] {
                assert!(
                    native.contains("\nM624 AQAAAAAAAAA=\nG1 X137.355 Y142.355\nG1 Z.8\n"),
                    "Native must retain the tower exit lift until after XY at Z.8"
                );
                assert!(
                    native.contains("\nM624 AgAAAAAAAAA=\nG1 X134.855 Y122.355\nG1 Z1\n"),
                    "Native must cancel the tower exit lift and emit XY then Z1"
                );
            }
        }),
    );
}

#[test]
fn x1c_tower_exit_uses_leading_physical_layer_z() {
    compare(
        DIFFERENT_HEIGHTS,
        "156923664d467b227d090ac261e689254255222aca91d0c02c596f25f85d5989",
        "different-heights",
    );
}

#[test]
fn x1c_tower_exit_matches_when_physical_layers_share_z() {
    compare(
        EQUAL_HEIGHTS,
        "a8a6d79a9ab7961ff4c7fa4604f6b7b9a51eb69e47e679e7d95a38e005bc2201",
        "equal-heights",
    );
}
