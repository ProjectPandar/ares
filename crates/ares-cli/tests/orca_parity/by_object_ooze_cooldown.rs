use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const TWO_TOOLS: &[u8] =
    include_bytes!("../../../../tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf");
const SECOND_ITEM: &str = "  <item objectid=\"2\" p:UUID=\"00000003-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 75 175 5\" printable=\"1\"/>";

#[test]
fn by_object_two_tools_without_tower_uses_standby_cooldown() {
    for flavor in ["marlin", "klipper", "reprapfirmware"] {
        compare(
            project(flavor, "by object"),
            &format!("by-object-ooze-{flavor}-"),
            |gcode| {
                let cooldowns: Vec<_> = gcode
                    .lines()
                    .filter(|line| line.ends_with(";cooldown"))
                    .collect();
                assert!(!cooldowns.is_empty());
                assert!(
                    cooldowns.iter().all(|line| line.contains("S190")),
                    "{cooldowns:?}"
                );
                assert!(gcode.contains("\nT1\n"));
            },
        );
    }
}

#[test]
fn by_layer_two_tools_without_tower_keeps_ordering_cooldown() {
    for flavor in ["marlin", "klipper", "reprapfirmware"] {
        compare(
            project(flavor, "by layer"),
            &format!("by-layer-ooze-{flavor}-"),
            |gcode| {
                assert!(gcode.contains("\nT1\n"));
                assert!(gcode.lines().any(|line| line.ends_with(";cooldown")));
            },
        );
    }
}

fn project(flavor: &str, sequence: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(TWO_TOOLS)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        match name.as_str() {
            "Metadata/project_settings.config" => {
                let mut config: Value = serde_json::from_reader(entry).unwrap();
                config["gcode_flavor"] = json!(flavor);
                config["print_sequence"] = json!(sequence);
                config["enable_prime_tower"] = json!("0");
                config["ooze_prevention"] = json!("1");
                config["standby_temperature_delta"] = json!("-30");
                config["extruder_clearance_radius"] = json!("5");
                config["extruder_clearance_height_to_rod"] = json!("60");
                config["extruder_clearance_height_to_lid"] = json!("100");
                config["extruder_clearance_max_radius"] = json!("5");
                config["machine_start_gcode"] =
                    json!("G28\nM104 S220 T0\nM104 S220 T1\nG1 X5 Y5 F6000\n");
                output
                    .start_file(&name, SimpleFileOptions::DEFAULT)
                    .unwrap();
                serde_json::to_writer(&mut output, &config).unwrap();
            }
            "3D/3dmodel.model" => {
                let mut text = String::new();
                std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
                let item = "<item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 175 175 5\" printable=\"1\"/>";
                assert_eq!(text.matches(item).count(), 1);
                text = text.replace(item, &format!("{item}\n{SECOND_ITEM}"));
                output
                    .start_file(&name, SimpleFileOptions::DEFAULT)
                    .unwrap();
                std::io::Write::write_all(&mut output, text.as_bytes()).unwrap();
            }
            "Metadata/model_settings.config" => {
                let mut text = String::new();
                std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
                assert_eq!(text.matches("</plate>").count(), 1);
                let instance = "    <model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      <metadata key=\"instance_id\" value=\"1\"/>\n      <metadata key=\"identify_id\" value=\"23\"/>\n    </model_instance>\n  </plate>";
                text = text.replace("  </plate>", instance);
                output
                    .start_file(&name, SimpleFileOptions::DEFAULT)
                    .unwrap();
                std::io::Write::write_all(&mut output, text.as_bytes()).unwrap();
            }
            _ => output.raw_copy_file(entry).unwrap(),
        }
    }
    output.finish().unwrap().into_inner()
}

fn compare(project: Vec<u8>, label: &str, inspect: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project, label);
    inspect(&case.native);
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
