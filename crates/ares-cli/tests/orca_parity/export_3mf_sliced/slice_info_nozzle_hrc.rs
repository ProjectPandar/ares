use super::compare;

const H2C_MIXED: &str = "cli-nozzle-volume-type/h2c-mixed-flow.3mf";
const BED_AND_TIMELAPSE: &str = "modifier-feature-filament/outer_wall.3mf";
const HRC_WARNING: &str = r#"<warning msg="the_actual_nozzle_hrc_smaller_than_the_required_nozzle_hrc" level="3" error_code ="1000C002"  />"#;

fn warnings(xml: &[u8]) -> Vec<&str> {
    std::str::from_utf8(xml)
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("<warning "))
        .collect()
}

fn check_slice_info(fixture: &str, options: &[&str], expect_hrc_warning: bool) {
    compare(
        fixture,
        "1",
        options,
        "Metadata/slice_info.config",
        |native, ares| {
            let native_text = std::str::from_utf8(native).unwrap();
            let ares_text = std::str::from_utf8(ares).unwrap();
            assert_eq!(
                native_text.contains(HRC_WARNING),
                expect_hrc_warning,
                "unexpected Native 1000C002 state for {fixture} {options:?}"
            );
            assert_eq!(ares_text, native_text);
        },
    );
}

#[test]
fn brass_nozzle_emits_nozzle_hrc_warning_matches_native() {
    check_slice_info(H2C_MIXED, &["--nozzle-type=brass,hardened_steel"], true);
}

#[test]
fn scalar_nozzle_hrc_overrides_nozzle_type_matches_native() {
    check_slice_info(
        H2C_MIXED,
        &["--nozzle-type=brass,hardened_steel", "--nozzle-hrc=60"],
        false,
    );
    check_slice_info(
        H2C_MIXED,
        &[
            "--nozzle-type=hardened_steel,hardened_steel",
            "--nozzle-hrc=10",
            "--required-nozzle-HRC=40,0",
        ],
        true,
    );
}

#[test]
fn tungsten_carbide_threshold_boundary_matches_native() {
    check_slice_info(
        H2C_MIXED,
        &[
            "--nozzle-type=tungsten_carbide,hardened_steel",
            "--required-nozzle-HRC=85,55",
        ],
        false,
    );
    check_slice_info(
        H2C_MIXED,
        &[
            "--nozzle-type=tungsten_carbide,hardened_steel",
            "--required-nozzle-HRC=86,55",
        ],
        true,
    );
}

#[test]
fn undefine_nozzle_skips_hrc_warning_matches_native() {
    check_slice_info(
        H2C_MIXED,
        &[
            "--nozzle-type=undefine,hardened_steel",
            "--required-nozzle-HRC=55,55",
        ],
        false,
    );
}

#[test]
fn nozzle_hrc_warning_orders_between_bed_temp_and_timelapse_matches_native() {
    compare(
        BED_AND_TIMELAPSE,
        "1",
        &["--nozzle-type=brass", "--required-nozzle-HRC=3"],
        "Metadata/slice_info.config",
        |native, ares| {
            let expected = warnings(native);
            assert_eq!(
                expected.len(),
                4,
                "expected 1000C001, 1000C002, 10018003, 1000C003"
            );
            assert!(expected[0].contains("1000C001"));
            assert!(expected[1].contains("1000C002"));
            assert!(expected[2].contains("10018003"));
            assert!(expected[3].contains("1000C003"));
            assert_eq!(
                std::str::from_utf8(ares).unwrap(),
                std::str::from_utf8(native).unwrap(),
            );
        },
    );
}
