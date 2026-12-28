#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    process::Command,
};

use serde_json::{Value, json};

const BASE: &[u8] = include_bytes!(
    "../../../../../tests/parity/print-order-as-obj-list/three-instance-default.3mf"
);

#[test]
fn by_object_multicolor_one_object_two_instances_drops_the_tower_like_native() {
    let input = fixture(true);
    let (root, native, ares) = run_pair("by-object-two-instances", &input);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let native_gcode = fs::read_to_string(root.join("native/out/plate_1.gcode")).unwrap();
    assert!(!native_gcode.contains(";TYPE:Prime tower"), "{root:?}");
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_result_matches(&root);
    let actual = fs::read_to_string(root.join("ares/out/plate_1.gcode")).unwrap();
    assert!(!actual.contains(";TYPE:Prime tower"), "{root:?}");
}

#[test]
fn by_object_multicolor_one_object_one_instance_keeps_the_tower_like_native() {
    let input = fixture(false);
    let (root, native, ares) = run_pair("by-object-one-instance", &input);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let native_gcode = fs::read(root.join("native/out/plate_1.gcode")).unwrap();
    assert!(
        String::from_utf8_lossy(&native_gcode).contains(";TYPE:Prime tower"),
        "{root:?}"
    );
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_result_matches(&root);
    let actual = fs::read_to_string(root.join("ares/out/plate_1.gcode")).unwrap();
    assert!(actual.contains(";TYPE:Prime tower"), "{root:?}");
}

fn assert_result_matches(root: &std::path::Path) {
    let native_result = fs::read(root.join("native/out/result.json")).unwrap();
    let ares_result = fs::read(root.join("ares/out/result.json")).unwrap();
    assert_eq!(
        crate::native_wall_clock::result_comparison_bytes(&ares_result),
        crate::native_wall_clock::result_comparison_bytes(&native_result),
        "{root:?}"
    );
}

fn fixture(two_instances: bool) -> Vec<u8> {
    let mut entries = entries(BASE);
    let mut config = config(&entries);
    config["print_sequence"] = json!("by object");
    config["enable_prime_tower"] = json!("1");
    config["timelapse_type"] = json!("0");
    config["enable_wrapping_detection"] = json!("0");
    config["printable_area"] = json!(["0x0", "220x0", "220x220", "0x220"]);
    config["wipe_tower_x"] = json!(["150"]);
    config["wipe_tower_y"] = json!(["150"]);
    config["skirt_loops"] = json!("0");
    config["brim_type"] = json!("no_brim");
    set(
        &mut entries,
        "Metadata/project_settings.config",
        &serde_json::to_vec(&config).unwrap(),
    );
    let mut model = String::from_utf8(take(&mut entries, "3D/3dmodel.model")).unwrap();
    let start = model.find("  <object id=\"4\"").unwrap();
    let end = start + model[start..].find("</object>").unwrap() + "</object>\n".len();
    model.replace_range(start..end, "");
    let build_start = model.find(" <build").unwrap();
    let build_end = build_start + model[build_start..].find("</build>").unwrap() + "</build>".len();
    let items = if two_instances {
        concat!(
            " <build p:UUID=\"2c7c17d8-22b5-4d84-8835-1976022ea369\">\n",
            "  <item objectid=\"2\" p:UUID=\"00000008-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 60 5\" printable=\"1\" auto_drop=\"1\"/>\n",
            "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 160 5\" printable=\"1\" auto_drop=\"1\"/>\n",
            " </build>"
        )
    } else {
        concat!(
            " <build p:UUID=\"2c7c17d8-22b5-4d84-8835-1976022ea369\">\n",
            "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 160 5\" printable=\"1\" auto_drop=\"1\"/>\n",
            " </build>"
        )
    };
    model.replace_range(build_start..build_end, items);
    set(&mut entries, "3D/3dmodel.model", model.as_bytes());
    let mut settings =
        String::from_utf8(take(&mut entries, "Metadata/model_settings.config")).unwrap();
    let start = settings.find("  <object id=\"4\">").unwrap();
    let end = start + settings[start..].find("</object>").unwrap() + "</object>\n".len();
    settings.replace_range(start..end, "");
    let start = settings
        .find("    <model_instance>\n      <metadata key=\"object_id\" value=\"4\"/>")
        .unwrap();
    let end = start
        + settings[start..].find("</model_instance>\n").unwrap()
        + "</model_instance>\n".len();
    settings.replace_range(start..end, "");
    settings = settings.replace(r#"key="extruder" value="2""#, r#"key="extruder" value="1""#);
    set(
        &mut entries,
        "Metadata/model_settings.config",
        settings.as_bytes(),
    );
    set(
        &mut entries,
        "Metadata/layer_config_ranges.xml",
        b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects><object id=\"1\"><range min_z=\"5\" max_z=\"10\"><option opt_key=\"extruder\">2</option><option opt_key=\"layer_height\">0.2</option></range></object></objects>\n",
    );
    rebuild(entries)
}

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>, zip::CompressionMethod)> {
    let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..input.len())
        .map(|index| {
            let mut member = input.by_index(index).unwrap();
            let mut data = Vec::new();
            member.read_to_end(&mut data).unwrap();
            (member.name().to_owned(), data, member.compression())
        })
        .collect()
}

fn config(entries: &[(String, Vec<u8>, zip::CompressionMethod)]) -> Value {
    let bytes = entries
        .iter()
        .find(|(name, _, _)| name == "Metadata/project_settings.config")
        .unwrap()
        .1
        .clone();
    serde_json::from_slice(&bytes).unwrap()
}

fn take(entries: &mut [(String, Vec<u8>, zip::CompressionMethod)], name: &str) -> Vec<u8> {
    let index = entries.iter().position(|(n, _, _)| n == name).unwrap();
    std::mem::take(&mut entries[index].1)
}

fn set(entries: &mut Vec<(String, Vec<u8>, zip::CompressionMethod)>, name: &str, bytes: &[u8]) {
    if let Some((_, data, _)) = entries.iter_mut().find(|(n, _, _)| n == name) {
        *data = bytes.to_vec();
    } else {
        entries.push((
            name.to_owned(),
            bytes.to_vec(),
            zip::CompressionMethod::Deflated,
        ));
    }
}

fn rebuild(entries: Vec<(String, Vec<u8>, zip::CompressionMethod)>) -> Vec<u8> {
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, compression) in entries {
        output
            .start_file(
                name,
                zip::write::SimpleFileOptions::default().compression_method(compression),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn run_pair(
    label: &str,
    input: &[u8],
) -> (
    std::path::PathBuf,
    std::process::Output,
    std::process::Output,
) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        panic!("official v2.5.5 reference required");
    };
    let root = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("input.3mf");
    fs::write(&project, input).unwrap();
    let native_dir = root.join("native/out");
    let ares_dir = root.join("ares/out");
    fs::create_dir_all(&native_dir).unwrap();
    fs::create_dir_all(&ares_dir).unwrap();
    let native = Command::new(runner.bin())
        .args(
            crate::runner::application::native_arguments(vec![
                "--slice".to_owned(),
                "0".to_owned(),
                "--outputdir".to_owned(),
                native_dir.display().to_string(),
                project.display().to_string(),
            ])
            .unwrap(),
        )
        .current_dir(&root)
        .output()
        .unwrap();
    let mut cli = Command::new(env!("CARGO_BIN_EXE_ares"));
    cli.args(["--slice", "0", "--outputdir"])
        .arg(&ares_dir)
        .arg(&project);
    if let Some(supply) = crate::runner::application::project_supply().unwrap() {
        cli.arg("--project-preset-catalog")
            .arg(&supply.catalog_path);
    }
    let ares = cli.current_dir(&root).output().unwrap();
    (root, native, ares)
}
