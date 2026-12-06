use crate::runner::native_stream_case;

const SOURCE: (&str, &[&str]) = (
    "no-move-z-lift",
    &[
        "GCodeWriter.cpp::GCodeWriter::travel_to_z:1156–1168",
        "GCode.cpp:4660–4700",
    ],
);

#[test]
fn j1_by_object_changed_tool_origin_lift_matches_native() {
    native_stream_case::check(
        SOURCE,
        "by-object-changed-tool",
        include_bytes!("../../../../tests/parity/no-move-z-lift/by-object-changed-tool.3mf"),
        "8372924fead0c512ff7b193e9fcd40c85539855fad7948ea2ae060db8c96ace8",
        (true, |reference, _| {
            assert!(
                reference
                    .native
                    .contains("G1 X188 Y98 F18000\nG1 Z8.04 F18000\n"),
                "Native must hop at the incoming origin: {:?}",
                reference.root
            );
        }),
    );
}

#[test]
fn j1_by_object_same_tool_origin_travel_matches_native() {
    native_stream_case::check(
        SOURCE,
        "by-object-same-tool",
        include_bytes!("../../../../tests/parity/no-move-z-lift/by-object-same-tool.3mf"),
        "7b436e4046afbf3fa196f3d3206b209a2905fc16bc6dbfe956ebb34a4db1dc57",
        (false, |_, _| {}),
    );
}

#[test]
fn j1_by_layer_two_tool_travel_matches_native() {
    native_stream_case::check(
        SOURCE,
        "by-layer-two-tools",
        include_bytes!("../../../../tests/parity/no-move-z-lift/by-layer-two-tools.3mf"),
        "9cc28ee74d45f187a9cf0c095781b833872dc46d9b85cad96c05e4548d934aa8",
        (true, |_, _| {}),
    );
}
