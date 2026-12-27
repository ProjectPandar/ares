use std::io::Read;

use super::support::{Runner, compare, replace_members};

const CUSTOM: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

fn member(input: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn edit_custom(input: &[u8], edit: impl Fn(&str) -> String) -> Vec<u8> {
    let text = String::from_utf8(member(input, "Metadata/custom_gcode_per_layer.xml")).unwrap();
    replace_members(
        input,
        &[(
            "Metadata/custom_gcode_per_layer.xml",
            Some(edit(&text).into_bytes()),
        )],
    )
}

#[test]
fn custom_gcode_raw_type_and_zero_extruder_load_export_match_native() {
    let Some(runner) = Runner::from_env("s5-custom-gcode") else {
        return;
    };
    let type_99 = edit_custom(CUSTOM, |text| text.replacen("type=\"0\"", "type=\"99\"", 1));
    let type_negative = edit_custom(CUSTOM, |text| text.replacen("type=\"0\"", "type=\"-1\"", 1));
    let extruder_zero = edit_custom(CUSTOM, |text| {
        text.replacen("extruder=\"1\"", "extruder=\"0\"", 1)
    });
    let single_extruder_zero = edit_custom(CUSTOM, |text| {
        text.replacen("extruder=\"1\"", "extruder=\"0\"", 1)
            .replace("type=\"2\"", "type=\"1\"")
    });
    for (label, input) in [
        ("custom-type-99", &type_99),
        ("custom-type-negative", &type_negative),
        ("custom-extruder-zero", &extruder_zero),
    ] {
        for (route, args) in [
            ("info", vec!["--info"]),
            ("export", vec!["--export-3mf", "out.3mf"]),
        ] {
            let case = format!("{label}-{route}");
            let (native, _) = compare(&runner, &case, ("saved.3mf", input), &args, |_| {});
            assert_eq!(native.code, Some(0), "{case}");
        }
    }
    for (label, input) in [
        ("custom-type-99-slice", &type_99),
        ("custom-type-negative-slice", &type_negative),
        ("custom-single-extruder-zero-slice", &single_extruder_zero),
    ] {
        let (native, _) = compare(
            &runner,
            label,
            ("saved.3mf", input),
            &["--outputdir", "out", "--slice", "1"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{label}");
    }
}

#[test]
fn custom_gcode_zero_extruder_slice_refuses_only_undefined_modes() {
    let Some(runner) = Runner::from_env("s5-custom-gcode-refuse") else {
        return;
    };
    for (label, edit) in [
        (
            "custom-colorchange-multi-extruder-zero",
            edit_custom(CUSTOM, |text| {
                text.replacen("extruder=\"1\"", "extruder=\"0\"", 1)
                    .replacen("</plate>", "<mode value=\"MultiExtruder\"/>\n</plate>", 1)
            }),
        ),
        (
            "custom-toolchange-zero",
            edit_custom(CUSTOM, |text| {
                text.replacen("type=\"0\"", "type=\"2\"", 1)
                    .replacen("extruder=\"1\"", "extruder=\"0\"", 1)
                    .replacen("</plate>", "<mode value=\"MultiAsSingle\"/>\n</plate>", 1)
            }),
        ),
    ] {
        let ares = super::support::run_ares_only(
            &runner,
            label,
            ("saved.3mf", &edit),
            &["--outputdir", "out", "--slice", "1"],
        );
        assert_ne!(ares.code, Some(0), "{label}");
        let stderr = String::from_utf8_lossy(&ares.stderr);
        assert!(stderr.contains("custom G-code"), "{label}: {stderr}");
    }
}
