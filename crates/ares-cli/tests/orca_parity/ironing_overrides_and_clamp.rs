//! Ironing filament overrides, `erIroning` feedrate index, and minimum spacing clamp.

#[test]
fn support_ironing_filament_speed_override_matches_native() {
    crate::runner::native_stream_case::check(
        (
            "ironing-overrides-and-clamp",
            &[
                "GCode.cpp:9552-9556::GCode::extrude_path",
                "GCode.cpp:7627-7628,7701::extrude_support",
            ],
        ),
        "support-ironing-filament-speed",
        include_bytes!(
            "../../../../tests/parity/ironing-overrides-and-clamp/support-ironing-filament-speed.3mf"
        ),
        "0b969ed2ac63bb9685d4823360c697f30d5afbb52eb8dba813f65c5b8040f53c",
        (false, |_, _| {}),
    );
}

#[test]
fn dual_support_ironing_solid_filament_speed_matches_native() {
    crate::runner::native_stream_case::check(
        (
            "ironing-overrides-and-clamp",
            &[
                "GCode.cpp:9552-9556::GCode::extrude_path",
                "GCode.cpp:7627-7628,7701::extrude_support",
            ],
        ),
        "dual-support-ironing-solid-filament-speed",
        include_bytes!(
            "../../../../tests/parity/ironing-overrides-and-clamp/dual-support-ironing-solid-filament-speed.3mf"
        ),
        "e7f31de0b55b7feeab6025e0d7638e474906e9a922e7ab30d147d71b6fab4f81",
        (false, |_, _| {}),
    );
}

#[test]
fn ams_self_index_ironing_speed_matches_native() {
    crate::runner::native_stream_case::check(
        (
            "ironing-overrides-and-clamp",
            &[
                "GCode.cpp:9552-9556::GCode::extrude_path",
                "Fill/Fill.cpp:1783-1795::Layer::make_ironing",
            ],
        ),
        "ams-self-index-ironing-speed",
        include_bytes!(
            "../../../../tests/parity/ironing-overrides-and-clamp/ams-self-index-ironing-speed.3mf"
        ),
        "3f2c91a47b354f704f9c6abec81d7a84604bb889e73c8240e3bf55ff0931e792",
        (false, |_, _| {}),
    );
}

#[test]
fn object_ironing_spacing_min_clamp_matches_native() {
    crate::runner::native_stream_case::check(
        (
            "ironing-overrides-and-clamp",
            &[
                "PrintConfig.hpp:213::IRONING_SPACING_MIN",
                "Fill/Fill.cpp:1784-1786::Layer::make_ironing",
            ],
        ),
        "object-ironing-spacing-min",
        include_bytes!(
            "../../../../tests/parity/ironing-overrides-and-clamp/object-ironing-spacing-min.3mf"
        ),
        "5a87cab66d249aa5d57b32b9618cfc5ac495214dbb7e6b27dad242952cadb07a",
        (false, |_, _| {}),
    );
}

#[test]
fn support_ironing_spacing_min_solid_matches_native() {
    crate::runner::native_stream_case::check(
        (
            "ironing-overrides-and-clamp",
            &[
                "PrintConfig.hpp:213::IRONING_SPACING_MIN",
                "Support/SupportParameters.hpp:78,336::SupportParameters",
            ],
        ),
        "support-ironing-spacing-min-solid",
        include_bytes!(
            "../../../../tests/parity/ironing-overrides-and-clamp/support-ironing-spacing-min-solid.3mf"
        ),
        "c6d1f1c73e9765b165c9729cd67a5e836afd85c7907fc44ab3d588d69ccf1815",
        (false, |_, _| {}),
    );
}

#[test]
fn modifier_filament_ironing_overrides_matches_native() {
    crate::runner::native_stream_case::check(
        (
            "ironing-overrides-and-clamp",
            &[
                "PrintConfig.hpp:1543-1546::DEF_PRINT_REGION_CONFIG",
                "Fill/Fill.cpp:1783-1795::Layer::make_ironing",
            ],
        ),
        "modifier-filament-ironing-overrides",
        include_bytes!(
            "../../../../tests/parity/ironing-overrides-and-clamp/modifier-filament-ironing-overrides.3mf"
        ),
        "edafb31456dcfac4b2e1b12dcb660f2011d69e27079f4755b54a727baa63b507",
        (false, |_, _| {}),
    );
}
