use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const TWO_TOOLS: &[u8] =
    include_bytes!("../../../../tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf");
const RESTART: &str = "; Begin next object";

#[test]
fn by_object_restart_applies_standby_temperature_after_initial_start() {
    for flavor in ["marlin", "klipper", "reprapfirmware"] {
        compare(
            project(flavor),
            &format!("by-object-restart-temperature-{flavor}-"),
            |gcode| {
                let (startup, rest) = gcode.split_once("\n;LAYER_CHANGE\n").unwrap();
                assert!(
                    has_temperature(startup, flavor, 205, 0),
                    "{flavor} start T0"
                );
                if flavor != "klipper" {
                    assert!(
                        has_temperature(startup, flavor, 230, 1),
                        "{flavor} start T1"
                    );
                }
                let (previous, next) = rest.split_once(&format!("\n{RESTART}\n")).unwrap();
                assert!(!next.contains(&format!("\n{RESTART}\n")));
                let (_, transition) = previous.rsplit_once(";LAYER_CHANGE\n").unwrap();
                assert!(
                    has_temperature(transition, flavor, 205, 0),
                    "{flavor} restart T0: {transition}"
                );
                assert!(
                    has_temperature(transition, flavor, 200, 1),
                    "{flavor} restart T1: {transition}"
                );
                assert!(!has_temperature(transition, flavor, 230, 1));
            },
        );
    }
}

fn project(flavor: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(TWO_TOOLS)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        match name.as_str() {
            "Metadata/project_settings.config" => {
                let mut config: Value = serde_json::from_reader(entry).unwrap();
                config["gcode_flavor"] = json!(flavor);
                config["print_sequence"] = json!("by object");
                config["enable_prime_tower"] = json!("0");
                config["printing_by_object_gcode"] = json!(RESTART);
                config["ooze_prevention"] = json!("1");
                config["standby_temperature_delta"] = json!("-30");
                config["nozzle_temperature"] = json!(["215", "225"]);
                config["nozzle_temperature_initial_layer"] = json!(["205", "230"]);
                config["machine_start_gcode"] = json!("G28\nG1 X5 Y5 F6000\n");
                config["extruder_clearance_radius"] = json!("5");
                config["extruder_clearance_height_to_rod"] = json!("60");
                config["extruder_clearance_height_to_lid"] = json!("100");
                config["extruder_clearance_max_radius"] = json!("5");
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
                let second = "  <item objectid=\"2\" p:UUID=\"00000003-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 75 175 5\" printable=\"1\"/>";
                text = text.replace(item, &format!("{item}\n{second}"));
                output
                    .start_file(&name, SimpleFileOptions::DEFAULT)
                    .unwrap();
                std::io::Write::write_all(&mut output, text.as_bytes()).unwrap();
            }
            "Metadata/model_settings.config" => {
                let mut text = String::new();
                std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
                assert_eq!(text.matches("  </plate>").count(), 1);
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

fn has_temperature(gcode: &str, flavor: &str, temperature: u32, tool: u32) -> bool {
    if flavor == "reprapfirmware" {
        return gcode
            .lines()
            .any(|line| line == format!("G10 S{temperature} P{tool} ; set nozzle temperature"));
    }
    gcode.lines().any(|line| {
        line == format!("M104 S{temperature} T{tool} ; set nozzle temperature")
            || line
                == format!(
                    "M109 S{temperature} T{tool} ; set nozzle temperature and wait for it to be reached"
                )
    })
}
