use crate::runner::native_stream_case;

const SOURCE: (&str, &[&str]) = (
    "no-move-z-lift",
    &[
        "GCodeWriter.cpp::GCodeWriter::travel_to_z:1156–1168",
        "GCode.cpp:4660–4700",
    ],
);

const SAME_TOOL_SOURCE: (&str, &[&str]) = (
    "same-tool-sequential-travel",
    &[
        "GCode.cpp:4664–4693,10646–10651",
        "GCodeWriter.cpp:901–931,1096–1105,1156–1173,1279–1294",
    ],
);

#[test]
fn kobra3_same_tool_zero_hop_origin_travel_matches_native() {
    native_stream_case::check(
        SAME_TOOL_SOURCE,
        "zero-hop",
        include_bytes!("../../../../tests/parity/no-move-z-lift/kobra3-by-object-zero-hop.3mf"),
        "46cbb5822b76ef33ada6f6fef440e9ec5b5b041708cbbbd0755ffd70862cee82",
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .contains("\nG1 X20 Y20 F21000\nM104 S220 ; set nozzle temperature\n"),
                "Native handoff must use an XY move at the outgoing layer Z: {:?}",
                reference.root
            );
        }),
    );
}

#[test]
fn kobra3_same_tool_stock_hop_origin_travel_matches_native() {
    native_stream_case::check(
        SAME_TOOL_SOURCE,
        "stock-hop",
        include_bytes!("../../../../tests/parity/no-move-z-lift/kobra3-by-object-stock-hop.3mf"),
        "efee4cfdebf94ee46b760e4feeb8392f757d1d720df9ee5403a3f8cd6d7b19a7",
        (false, |_, _| {}),
    );
}

const OBJECT_TEMPLATE_SOURCE: (&str, &[&str]) = (
    "sequential-template-position",
    &["GCode.cpp:4697–4706,5385–5414"],
);

#[test]
fn kobra3_object_template_position_assignment_matches_native() {
    native_stream_case::check(
        OBJECT_TEMPLATE_SOURCE,
        "x-writeback",
        include_bytes!(
            "../../../../tests/parity/no-move-z-lift/kobra3-object-template-x-writeback.3mf"
        ),
        "bab3fe1ebd2f54cd255b23d6b61c4c698add7477c69b11d6b8a030e9cf87c49a",
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .contains("\nG1 X30 F21000\n; object restart 1\n")
            );
            assert!(
                reference
                    .native
                    .contains("\nG1 X25.046 Y25.369 Z.2 F21000\n")
            );
        }),
    );
}

#[test]
fn kobra3_object_template_raw_move_matches_native() {
    native_stream_case::check(
        OBJECT_TEMPLATE_SOURCE,
        "x-move",
        include_bytes!("../../../../tests/parity/no-move-z-lift/kobra3-object-template-x-move.3mf"),
        "43db81cca1431638cf19694f60aadf88726e333190f7ba88a670dbd8412ba9b5",
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .contains("\nG1 X30 F21000\n; object restart 1\n")
            );
            assert!(
                reference
                    .native
                    .contains("\nG1 X20.005 Y25.374 Z.2 F21000\n")
            );
        }),
    );
}

const FILE_START_SOURCE: (&str, &[&str]) = (
    "file-start-writer-position",
    &["GCode.cpp:4221–4231,5385–5414", "GCodeWriter.hpp:203"],
);

#[test]
fn kobra3_file_start_position_assignment_matches_native() {
    native_stream_case::check(
        FILE_START_SOURCE,
        "file-start-writeback",
        include_bytes!("../../../../tests/parity/no-move-z-lift/kobra3-file-start-writeback.3mf"),
        "b154b0acf509ef1e8bcdc82b379f4ccd8f0f4d4ae51634fee884be95a058e414",
        (false, |reference, _| {
            assert!(reference.native.contains("\nG1 E1 F3600\n"));
        }),
    );
}

#[test]
fn kobra3_file_start_raw_move_matches_native() {
    native_stream_case::check(
        FILE_START_SOURCE,
        "file-start-move",
        include_bytes!("../../../../tests/parity/no-move-z-lift/kobra3-file-start-move.3mf"),
        "c9a8008b246d1842e94fe58cf1b4c3d730334a8bb8260d45e8b9d487b94835d6",
        (false, |reference, _| {
            assert!(reference.native.contains("\nG1 E1 F3600\n"));
        }),
    );
}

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

fn check_filament_template(upstream: &str, label: &str, project: &[u8], sha: &str) {
    native_stream_case::check(
        ("role-wrapping-template-filament", &[upstream]),
        label,
        project,
        sha,
        (true, |reference, _| {
            for color in ["#DDAAAA", "#AACCDD"] {
                assert!(
                    reference
                        .native
                        .contains(&format!("\n; active filament {color}\n")),
                    "Native did not render the marker for {color}"
                );
            }
        }),
    );
}

#[test]
fn j1_role_template_legacy_filament_matches_native() {
    check_filament_template(
        "GCode.cpp:9813–9835",
        "role-legacy",
        include_bytes!("../../../../tests/parity/role-wrapping-template-filament/role-legacy.3mf"),
        "01bc78eb45c1526e2fc721587021b8e6118c44aef451d453297c6da62881c87e",
    );
}

#[test]
fn j1_role_template_indexed_filament_matches_native() {
    check_filament_template(
        "GCode.cpp:9813–9835",
        "role-indexed",
        include_bytes!("../../../../tests/parity/role-wrapping-template-filament/role-indexed.3mf"),
        "a4075eabe88ccd065c7518999401087ebd15dd49841ba7c149f0d8d3e8cfdac8",
    );
}

#[test]
fn j1_wrapping_template_legacy_filament_matches_native() {
    check_filament_template(
        "GCode.cpp:7425–7434",
        "wrap-legacy",
        include_bytes!("../../../../tests/parity/role-wrapping-template-filament/wrap-legacy.3mf"),
        "154c16e8f04103f6983a04c0e38801c6949837d5044a89305eb5eb7f0b8bc7aa",
    );
}

#[test]
fn j1_wrapping_template_indexed_filament_matches_native() {
    check_filament_template(
        "GCode.cpp:7425–7434",
        "wrap-indexed",
        include_bytes!("../../../../tests/parity/role-wrapping-template-filament/wrap-indexed.3mf"),
        "f185c4f2929b0a993cfc1893c23656079b96a6c6e06b8fdc105176e7f40bff66",
    );
}

fn check_start_filament(
    (upstream, object_restart): (&str, bool),
    label: &str,
    project: &[u8],
    sha: &str,
) {
    native_stream_case::check(
        ("start-template-filament", &[upstream]),
        label,
        project,
        sha,
        (object_restart, |reference, _| {
            if object_restart {
                assert!(
                    reference
                        .native
                        .contains("\n; object filament #307CC0\nM106 S0\n;LAYER_CHANGE\n;Z:0.2\n")
                );
            } else {
                assert!(reference.native.starts_with("; file filament #307CC0\n"));
            }
        }),
    );
}

#[test]
fn j1_file_start_legacy_filament_matches_native() {
    check_start_filament(
        ("GCode.cpp:4226–4231", false),
        "file-legacy",
        include_bytes!("../../../../tests/parity/start-template-filament/file-legacy.3mf"),
        "40840e5f7fc756ea314d286780a094d5dc5b2003c1441676e7c32fa5d3a5f405",
    );
}

#[test]
fn j1_file_start_indexed_filament_matches_native() {
    check_start_filament(
        ("GCode.cpp:4226–4231", false),
        "file-indexed",
        include_bytes!("../../../../tests/parity/start-template-filament/file-indexed.3mf"),
        "6ba67b5af8a849b559aafab09d13907d8aaecb30f95e05abd58568366dc5a94b",
    );
}

#[test]
fn j1_object_restart_legacy_filament_matches_native() {
    check_start_filament(
        ("GCode.cpp:4656–4660,4697–4701", true),
        "object-legacy",
        include_bytes!("../../../../tests/parity/start-template-filament/object-legacy.3mf"),
        "60466e5c09f7852af66a867d6f81b9a3f1f9edfdcfb58d1dcde3ea19c5490305",
    );
}

#[test]
fn j1_object_restart_indexed_filament_matches_native() {
    check_start_filament(
        ("GCode.cpp:4656–4660,4697–4701", true),
        "object-indexed",
        include_bytes!("../../../../tests/parity/start-template-filament/object-indexed.3mf"),
        "6c0f9e475cb4b25659a645c40d891222faaf32246ba9042783cfb72219eb14de",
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
