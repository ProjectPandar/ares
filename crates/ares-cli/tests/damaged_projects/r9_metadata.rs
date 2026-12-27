use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const SETTINGS: &str = "Metadata/model_settings.config";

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

fn edit_settings(input: &[u8], change: impl Fn(&str) -> String) -> Vec<u8> {
    let text = String::from_utf8(member(input, SETTINGS)).unwrap();
    replace_members(input, &[(SETTINGS, Some(change(&text).into_bytes()))])
}

#[test]
fn plate_instance_metadata_uses_atoi_defaults_and_skips_missing() {
    let Some(runner) = Runner::from_env("r9-metadata") else {
        return;
    };
    let cases = [
        (
            "object-id-text",
            edit_settings(SIMPLE, |text| {
                text.replacen(
                    "<metadata key=\"object_id\" value=\"2\"/>",
                    "<metadata key=\"object_id\" value=\"abc\"/>",
                    1,
                )
            }),
        ),
        (
            "object-id-missing",
            edit_settings(SIMPLE, |text| {
                text.replacen("<metadata key=\"object_id\" value=\"2\"/>\n", "", 1)
            }),
        ),
        (
            "instance-id-missing",
            edit_settings(SIMPLE, |text| {
                text.replacen("<metadata key=\"instance_id\" value=\"0\"/>\n", "", 1)
            }),
        ),
        (
            "identify-id-missing",
            edit_settings(SIMPLE, |text| {
                text.replacen("<metadata key=\"identify_id\" value=\"14\"/>", "", 1)
            }),
        ),
        (
            "identify-id-text",
            edit_settings(SIMPLE, |text| {
                text.replacen(
                    "<metadata key=\"identify_id\" value=\"14\"/>",
                    "<metadata key=\"identify_id\" value=\"abc\"/>",
                    1,
                )
            }),
        ),
    ];
    for (label, damaged) in cases {
        for args in [
            vec!["--info"],
            vec!["--export-3mf", "out.3mf"],
            vec!["--slice", "1", "--outputdir", "out"],
        ] {
            let case = format!("{label}-{}", args[0]);
            let (native, _) = compare(&runner, &case, ("saved.3mf", &damaged), &args, |dir| {
                std::fs::create_dir_all(dir.join("out")).unwrap()
            });
            assert!(matches!(native.code, Some(0 | 250)), "{case}");
        }
    }
}
