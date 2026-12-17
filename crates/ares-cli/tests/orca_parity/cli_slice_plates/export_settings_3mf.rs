use super::export_settings::compare_case;

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";

macro_rules! case {
    ($name:ident, $fixture:expr, $exit:expr, $outputdir:expr, $($arg:expr),+ $(,)?) => {
        #[test]
        fn $name() {
            compare_case($fixture, &[$($arg),+], $exit, $outputdir);
        }
    };
}

// Successful export-3mf shapes pass `--debug 0` so 00000.log is absent on
// both sides; default debug emits Native-only headless GLFW/OpenGL records.
macro_rules! success {
    ($name:ident, $fixture:expr, $outputdir:expr, $($arg:expr),+ $(,)?) => {
        #[test]
        fn $name() {
            compare_case($fixture, &["--debug", "0", $($arg),+], 0, $outputdir);
        }
    };
}

success!(
    unsliced_settings_then_3mf_matches_native,
    MK4,
    false,
    "--export-settings",
    "settings.json",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

success!(
    unsliced_3mf_then_settings_matches_native,
    MK4,
    false,
    "--export-3mf",
    "out.3mf",
    "--export-settings",
    "settings.json",
    "saved.3mf"
);

success!(
    unsliced_outputdir_settings_then_3mf_matches_native,
    MK4,
    true,
    "--outputdir",
    "out",
    "--export-settings",
    "settings.json",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

success!(
    unsliced_outputdir_3mf_then_settings_matches_native,
    MK4,
    true,
    "--outputdir",
    "out",
    "--export-3mf",
    "out.3mf",
    "--export-settings",
    "settings.json",
    "saved.3mf"
);

success!(
    unsliced_with_override_matches_native,
    MK4,
    false,
    "--wall-loops",
    "2",
    "--export-settings",
    "settings.json",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

success!(
    sliced_outputdir_settings_then_3mf_matches_native,
    MK4,
    true,
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--export-settings",
    "settings.json",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

success!(
    sliced_outputdir_3mf_then_settings_matches_native,
    MK4,
    true,
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--export-3mf",
    "out.3mf",
    "--export-settings",
    "settings.json",
    "saved.3mf"
);

success!(
    sliced_without_outputdir_settings_then_3mf_matches_native,
    MK4,
    false,
    "--slice",
    "1",
    "--export-settings",
    "settings.json",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

success!(
    sliced_without_outputdir_3mf_then_settings_matches_native,
    MK4,
    false,
    "--slice",
    "1",
    "--export-3mf",
    "out.3mf",
    "--export-settings",
    "settings.json",
    "saved.3mf"
);

success!(
    sliced_outputdir_with_override_matches_native,
    MK4,
    true,
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--wall-loops",
    "2",
    "--export-settings",
    "settings.json",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

success!(
    sliced_outputdir_with_printer_override_matches_native,
    MK4,
    true,
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--printer-settings-id",
    "census",
    "--export-settings",
    "settings.json",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

success!(
    slice_zero_outputdir_settings_then_3mf_matches_native,
    MK4,
    true,
    "--slice",
    "0",
    "--outputdir",
    "out",
    "--export-settings",
    "settings.json",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

success!(
    slice_zero_outputdir_3mf_then_settings_matches_native,
    MK4,
    true,
    "--slice",
    "0",
    "--outputdir",
    "out",
    "--export-3mf",
    "out.3mf",
    "--export-settings",
    "settings.json",
    "saved.3mf"
);

success!(
    two_plates_slice_two_without_outputdir_3mf_then_settings_matches_native,
    TWO_PLATES,
    false,
    "--slice",
    "2",
    "--export-3mf",
    "out.3mf",
    "--export-settings",
    "settings.json",
    "saved.3mf"
);

case!(
    stdout_unsliced_settings_then_3mf_conflict_matches_native,
    MK4,
    254,
    false,
    "--export-settings",
    "-",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

case!(
    stdout_unsliced_3mf_then_settings_conflict_matches_native,
    MK4,
    254,
    false,
    "--export-3mf",
    "out.3mf",
    "--export-settings",
    "-",
    "saved.3mf"
);

case!(
    stdout_unsliced_outputdir_conflict_matches_native,
    MK4,
    254,
    true,
    "--outputdir",
    "out",
    "--export-settings",
    "-",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

case!(
    stdout_slice_first_conflict_matches_native,
    MK4,
    254,
    true,
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--export-settings",
    "-",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

case!(
    stdout_3mf_first_conflict_matches_native,
    MK4,
    254,
    true,
    "--export-3mf",
    "out.3mf",
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--export-settings",
    "-",
    "saved.3mf"
);

case!(
    invalid_plate_settings_then_3mf_matches_native,
    MK4,
    254,
    true,
    "--slice",
    "5",
    "--outputdir",
    "out",
    "--export-settings",
    "settings.json",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

case!(
    invalid_plate_3mf_then_settings_matches_native,
    MK4,
    254,
    true,
    "--slice",
    "5",
    "--outputdir",
    "out",
    "--export-3mf",
    "out.3mf",
    "--export-settings",
    "settings.json",
    "saved.3mf"
);

case!(
    mtcpp_settings_first_matches_native,
    MK4,
    197,
    true,
    "--export-settings",
    "settings.json",
    "--mtcpp",
    "11",
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

case!(
    mtcpp_settings_after_matches_native,
    MK4,
    197,
    true,
    "--mtcpp",
    "11",
    "--slice",
    "1",
    "--outputdir",
    "out",
    "--export-3mf",
    "out.3mf",
    "--export-settings",
    "settings.json",
    "saved.3mf"
);

success!(
    export_3mf_only_control_matches_native,
    MK4,
    false,
    "--export-3mf",
    "out.3mf",
    "saved.3mf"
);

case!(
    export_settings_only_control_matches_native,
    MK4,
    0,
    false,
    "--export-settings",
    "settings.json",
    "saved.3mf"
);
