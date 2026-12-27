use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use super::support::{Runner, compare};

const MIXED: &[u8] =
    include_bytes!("../../../../tests/parity/h2c-static-flush-mixed-slot/active-mixed.3mf");
const LEFT: &[u8] = include_bytes!("../../../../tests/parity/nozzle-reader-clearance/left.3mf");

fn rewrite(project: &[u8], mutate: impl Fn(&str, Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let bytes = mutate(member.name(), bytes);
        output.start_file(member.name(), options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn mixed_refusal() -> Vec<u8> {
    rewrite(MIXED, |name, bytes| {
        if name == "Metadata/project_settings.config" {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            value["enable_mixed_color_sublayer"] = json!("1");
            value["filament_type"] = json!(["PLA", "PETG", "PLA"]);
            value["filament_printable"] = json!(["2", "2", "2"]);
            return serde_json::to_vec(&value).unwrap();
        }
        if name == "Metadata/model_settings.config" {
            return String::from_utf8(bytes)
                .unwrap()
                .replace(
                    "<metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>",
                    "<metadata key=\"filament_map_mode\" value=\"Manual\"/>",
                )
                .into_bytes();
        }
        bytes
    })
}

#[test]
fn mixed_and_manual_map_refusals_keep_zero_report_config() {
    let Some(runner) = Runner::from_env("review-d-report") else {
        return;
    };
    for (label, input, expected) in [
        ("mixed-refusal-export3mf", mixed_refusal(), 187),
        ("manual-map-66-export3mf", LEFT.to_vec(), 190),
    ] {
        for args in [
            vec!["--slice", "1", "--export-3mf", "out.3mf"],
            vec!["--export-3mf", "out.3mf", "--slice", "1"],
        ] {
            let case = format!("{label}-{}", args.join("-"));
            let (native, _) = compare(&runner, &case, ("saved.3mf", &input), &args, |_| {});
            assert_eq!(native.code, Some(expected), "{case}");
        }
    }
}
