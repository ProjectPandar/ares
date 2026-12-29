#![cfg(target_os = "linux")]
//! `Print.cpp:3750-3800,4551-4590,5325-5340`, `ToolOrdering.cpp:594-610,3140-3146`,
//! `PrintConfig.cpp:10515-10544`: by-object tower planning uses the print-wide
//! tool ordering grouping while export uses the separate psSkirtBrim listing.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner,
    runner::{application::cli_command, native_api_cli::NativeCase},
};

const BASE: &[u8] = include_bytes!("../../../../tests/parity/nozzle-flush-dataset/D1.3mf");
const CUSTOM_GCODE: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
<custom_gcodes_per_layer>\n\
<plate>\n\
<plate_info id=\"1\"/>\n\
<layer top_z=\"2\" type=\"2\" extruder=\"2\" color=\"\" extra=\"\" gcode=\"tool_change\"/>\n\
<mode value=\"MultiAsSingle\"/>\n\
</plate>\n\
</custom_gcodes_per_layer>\n";

const MATRIX: [(usize, bool, &str); 8] = [
    (1, false, "by layer"),
    (1, false, "by object"),
    (1, true, "by layer"),
    (1, true, "by object"),
    (2, false, "by layer"),
    (2, false, "by object"),
    (2, true, "by layer"),
    (2, true, "by object"),
];

#[test]
fn by_object_prime_tower_uses_print_wide_nozzle_grouping() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (copies, tool_change, sequence) in MATRIX {
        check_case(&runner, copies, tool_change, sequence);
    }
}

fn check_case(runner: &OrcaRunner, copies: usize, tool_change: bool, sequence: &str) {
    let label = format!(
        "copies{copies}-tool{tool_change}-{}",
        sequence.replace(' ', "-")
    );
    let project = project(copies, tool_change, sequence);
    let case = NativeCase::slice(runner, &project, &format!("by-object-group-{label}-"));
    let ares_path = case.root.join("ares.gcode");
    let output = cli_command()
        .args(["slice", "-o"])
        .arg(&ares_path)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{label}: Ares CLI failed: {:?}",
        output
    );
    let ares = fs::read_to_string(&ares_path).unwrap();
    for prefix in [
        "; enable_prime_tower = ",
        "; filament_map = ",
        "; filament_nozzle_map = ",
    ] {
        assert_eq!(
            setting_line(&case.native, prefix),
            setting_line(&ares, prefix),
            "{label}: {prefix}"
        );
    }
    assert_eq!(g29_area(&case.native), g29_area(&ares), "{label}: G29 area");
}

fn setting_line<'a>(gcode: &'a str, prefix: &str) -> Option<&'a str> {
    gcode.lines().find(|line| line.starts_with(prefix))
}

fn g29_area(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("G29 A"))
        .collect()
}

fn project(copies: usize, tool_change: bool, sequence: &str) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        bytes = match name.as_str() {
            "Metadata/project_settings.config" => settings(&bytes, sequence),
            "3D/3dmodel.model" if copies == 2 => second_copy_model(&bytes),
            "Metadata/model_settings.config" if copies == 2 => second_copy_settings(&bytes),
            _ => bytes,
        };
        writer
            .start_file(&name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    if tool_change {
        writer
            .start_file(
                "Metadata/custom_gcode_per_layer.xml",
                SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(CUSTOM_GCODE.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn settings(bytes: &[u8], sequence: &str) -> Vec<u8> {
    let mut config: Value = serde_json::from_slice(bytes).unwrap();
    config["print_sequence"] = json!(sequence);
    config["enable_prime_tower"] = json!("1");
    config["extruder_clearance_radius"] = json!("15");
    config["wipe_tower_x"] = json!(["30"]);
    config["wipe_tower_y"] = json!(["30"]);
    serde_json::to_vec(&config).unwrap()
}

fn second_copy_model(bytes: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).unwrap();
    let item = "<item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" \
transform=\"1 0 0 0 1 0 0 0 1 138.25 128 5\" printable=\"1\" auto_drop=\"1\"/>";
    let second = "<item objectid=\"2\" p:UUID=\"00000003-b1ec-4553-aec9-835e5b724bb4\" \
transform=\"1 0 0 0 1 0 0 0 1 168.25 128 5\" printable=\"1\" auto_drop=\"1\"/>";
    assert!(text.contains(item));
    text.replace(item, &format!("{item}\n  {second}"))
        .into_bytes()
}

fn second_copy_settings(bytes: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).unwrap();
    let instance = "<model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      \
<metadata key=\"instance_id\" value=\"0\"/>\n      \
<metadata key=\"identify_id\" value=\"14\"/>\n    </model_instance>";
    assert!(text.contains(instance));
    let second = instance
        .replace("value=\"0\"", "value=\"1\"")
        .replace("value=\"14\"", "value=\"15\"");
    text.replace(instance, &format!("{instance}\n    {second}"))
        .into_bytes()
}
