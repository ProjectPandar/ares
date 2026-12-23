use crate::runner::native_stream_case;

const UPSTREAM: &[&str] = &[
    "GCodeWriter.hpp:192-197,318-373",
    "GCodeWriter.cpp:980-1139,1683-1724",
    "Extruder.cpp:70-84",
];

const PRESSURE_EQUALIZER_UPSTREAM: &[&str] = &[
    "GCode/PressureEqualizer.cpp:44-46,930-967",
    "GCode/PressureEqualizer.hpp:88",
    "GCodeWriter.hpp:334-336,366-368,406-417",
    "ExtrusionEntity.hpp:113-118",
];

#[test]
fn stock_profile_emits_high_precision_xy_and_relative_e() {
    check(
        "stock-precision",
        include_bytes!("../../../../../tests/parity/high-precision-gcode/stock-precision.3mf"),
        "1237799ea5394800f39b3dc191bf235d77c409f89c8fab6483ac736565ec12ff",
        false,
    );
}

#[test]
fn high_precision_preserves_fractional_z_hop_and_layer_return() {
    check(
        "fractional-z-hop",
        include_bytes!("../../../../../tests/parity/high-precision-gcode/fractional-z-hop.3mf"),
        "93173d93cf49a4061458f934f961a8d542b4bc5693bcaa5f1e75a084b70449e1",
        true,
    );
}

#[test]
fn pressure_equalized_extrusions_use_export_precision() {
    native_stream_case::check(
        (
            "pressure-equalizer-high-precision",
            PRESSURE_EQUALIZER_UPSTREAM,
        ),
        "pe-high-precision",
        include_bytes!(
            "../../../../../tests/parity/pressure-equalizer-high-precision/pe-high-precision.3mf"
        ),
        "5ab5bf12d0d860d84728b6715484e2bb9b4a0202efb850e8160680e6182b4094",
        (false, |reference, _| {
            for option in [
                "; high_precision_gcode = 1",
                "; max_volumetric_extrusion_rate_slope = 0.5",
            ] {
                assert!(reference.native.lines().any(|line| line == option));
            }
            assert!(
                reference.native.lines().any(|line| {
                    let Some(words) = line.split(';').next().unwrap().strip_prefix("G1 ") else {
                        return false;
                    };
                    has_digits(words, b"XY", 4) && has_digits(words, b"E", 6)
                }),
                "Native must emit pressure-equalized extrusions with high precision XY and E"
            );
        }),
    );
}

fn check(label: &str, project: &[u8], sha: &str, fractional_hop: bool) {
    native_stream_case::check(
        ("high-precision-gcode", UPSTREAM),
        label,
        project,
        sha,
        (false, |reference, _| {
            for option in [
                "; high_precision_gcode = 1",
                "; spiral_mode = 0",
                "; fan_speedup_time = 0",
                "; max_volumetric_extrusion_rate_slope = 0",
            ] {
                assert!(reference.native.lines().any(|line| line == option));
            }
            let motion = reference.native.split_once(";LAYER_CHANGE\n").unwrap().1;
            assert!(
                motion.lines().any(|line| {
                    let Some(words) = line.split(';').next().unwrap().strip_prefix("G1 ") else {
                        return false;
                    };
                    has_digits(words, b"XY", 4) && has_digits(words, b"E", 6)
                }),
                "Native must extrude with high precision XY and E"
            );
            if fractional_hop {
                let (_, after_hop) = motion
                    .split_once("\nG1 Z.6004 F")
                    .expect("Native must lift");
                assert!(after_hop.lines().any(|line| line == "G1 Z.2"));
            }
        }),
    );
}

fn has_digits(words: &str, axes: &[u8], digits: usize) -> bool {
    words.split_ascii_whitespace().any(|word| {
        axes.contains(&word.as_bytes()[0])
            && word.split_once('.').is_some_and(|(_, fraction)| {
                fraction.len() == digits && fraction.bytes().all(|byte| byte.is_ascii_digit())
            })
    })
}
