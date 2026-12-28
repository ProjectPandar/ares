#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::{Command, Output},
};

use serde_json::{Value, json};

const BASE: &[u8] =
    include_bytes!("../../../../../tests/parity/print-order-as-obj-list/class-default.3mf");
const INTERFACE: &[u8] =
    include_bytes!("../../../../../tests/parity/non-tower-flush-precision/interface.3mf");

#[test]
fn certain_parts_layering_is_refused_before_slicing_like_native() {
    let input = class_fixture(
        Some(
            r#"<object id="1"><range min_z="0" max_z="10"><option opt_key="layer_height">0.1</option></range></object>"#,
        ),
        false,
    );
    let (root, native, _) = run_pair("layering-certain", &input);
    assert_eq!(native.status.code(), Some(205), "{root:?}");
    assert_eq!(
        result(&root.join("native/out/result.json"))["return_code"],
        -51
    );
}

#[test]
fn uncertain_support_plate_slices_when_no_support_is_generated() {
    let input = class_fixture(
        Some(
            r#"<object id="1"><range min_z="0" max_z="10"><option opt_key="layer_height">0.1</option></range></object>"#,
        ),
        true,
    );
    compare_success("layering-uncertain-no-support", input, false);
}

#[test]
fn uncertain_support_plate_refuses_layering_after_slicing() {
    let input = overhang_fixture();
    let (root, native, ares) = run_pair("layering-uncertain-support", &input);
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    assert_eq!(
        result(&root.join("native/out/result.json"))["return_code"],
        -100
    );
    assert!(
        String::from_utf8_lossy(&native.stderr).contains("prime tower"),
        "witness native stderr: {root:?}"
    );
    assert_rejection(&root, &native, &ares);
}

#[test]
fn no_sparse_layers_allows_a_far_object_when_the_tower_keeps_up() {
    compare_success("sparse-far-tower-keeps-up", sparse_fixture(false), true);
}

#[test]
fn no_sparse_layers_refuses_a_far_object_after_slicing_when_the_tower_lags() {
    let input = sparse_fixture(true);
    let (root, native, ares) = run_pair("sparse-far-tower-lags", &input);
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    assert_eq!(
        result(&root.join("native/out/result.json"))["return_code"],
        -100
    );
    assert!(
        String::from_utf8_lossy(&native.stderr).contains("No sparse layers"),
        "witness native stderr: {root:?}"
    );
    assert_rejection(&root, &native, &ares);
}

fn class_fixture(ranges: Option<&str>, support: bool) -> Vec<u8> {
    let mut entries = entries(BASE);
    let mut config = config(&entries);
    if support {
        config["enable_support"] = json!("1");
        config["support_type"] = json!("normal(auto)");
        config["support_threshold_angle"] = json!("30");
        config["support_filament"] = json!("1");
        config["support_interface_filament"] = json!("2");
        config["layer_change_gcode"] = json!("G92 E0\n");
    }
    config["printable_area"] = json!(["0x0", "256x0", "256x256", "0x256"]);
    config["wipe_tower_x"] = json!(["220"]);
    config["wipe_tower_y"] = json!(["220"]);
    config["prime_tower_width"] = json!("20");
    config["skirt_loops"] = json!("0");
    config["brim_type"] = json!("no_brim");
    set(
        &mut entries,
        "Metadata/project_settings.config",
        &serde_json::to_vec(&config).unwrap(),
    );
    let settings = String::from_utf8(take(&mut entries, "Metadata/model_settings.config")).unwrap();
    let settings = if support {
        settings.replace(r#"key="extruder" value="2""#, r#"key="extruder" value="1""#)
    } else {
        settings
    };
    set(
        &mut entries,
        "Metadata/model_settings.config",
        settings.as_bytes(),
    );
    if let Some(xml) = ranges {
        set(
            &mut entries,
            "Metadata/layer_config_ranges.xml",
            ranges_xml(xml).as_bytes(),
        );
    }
    rebuild(entries)
}

fn overhang_fixture() -> Vec<u8> {
    let mut entries = entries(INTERFACE);
    let mut config = config(&entries);
    config["enable_prime_tower"] = json!("1");
    config["prime_tower_width"] = json!("20");
    config["wipe_tower_x"] = json!(["220"]);
    config["wipe_tower_y"] = json!(["220"]);
    config["printable_area"] = json!(["0x0", "256x0", "256x256", "0x256"]);
    config["support_interface_top_layers"] = json!("2");
    config["support_filament"] = json!("1");
    config["support_interface_filament"] = json!("2");
    config["support_style"] = json!("default");
    config["support_type"] = json!("normal(auto)");
    config["support_threshold_angle"] = json!("30");
    set(
        &mut entries,
        "Metadata/project_settings.config",
        &serde_json::to_vec(&config).unwrap(),
    );
    let mut model = String::from_utf8(take(&mut entries, "3D/3dmodel.model")).unwrap();
    let object4 = concat!(
        "  <object id=\"4\" p:UUID=\"00000004-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\">\n",
        "   <components>\n",
        "    <component p:path=\"/3D/Objects/half.stl_1.model\" objectid=\"1\" p:UUID=\"00020000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 3.75\"/>\n",
        "   </components>\n",
        "  </object>\n"
    );
    let end = model.find(" </resources>").unwrap();
    model.insert_str(end, object4);
    let build_start = model.find(" <build").unwrap();
    let build_end = build_start + model[build_start..].find("</build>").unwrap() + "</build>".len();
    model.replace_range(
        build_start..build_end,
        concat!(
            " <build p:UUID=\"2c7c17d8-22b5-4d84-8835-1976022ea369\">\n",
            "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 80 128 0\" printable=\"1\"/>\n",
            "  <item objectid=\"4\" p:UUID=\"00000006-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 170 128 0\" printable=\"1\"/>\n",
            " </build>"
        ),
    );
    set(&mut entries, "3D/3dmodel.model", model.as_bytes());
    let mut settings =
        String::from_utf8(take(&mut entries, "Metadata/model_settings.config")).unwrap();
    let part4 = concat!(
        "  <object id=\"4\">\n",
        "    <metadata key=\"name\" value=\"half.stl\"/>\n",
        "    <metadata key=\"extruder\" value=\"1\"/>\n",
        "    <part id=\"3\" subtype=\"normal_part\">\n",
        "      <metadata key=\"name\" value=\"half.stl\"/>\n",
        "      <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 3.75 0 0 0 1\"/>\n",
        "      <metadata key=\"source_file\" value=\"half.stl\"/>\n",
        "      <metadata key=\"source_object_id\" value=\"0\"/>\n",
        "      <metadata key=\"source_volume_id\" value=\"1\"/>\n",
        "      <metadata key=\"source_offset_x\" value=\"0\"/>\n",
        "      <metadata key=\"source_offset_y\" value=\"0\"/>\n",
        "      <metadata key=\"source_offset_z\" value=\"3.75\"/>\n",
        "      <mesh_stat edges_fixed=\"0\" degenerate_facets=\"0\" facets_removed=\"0\" facets_reversed=\"0\" backwards_edges=\"0\"/>\n",
        "    </part>\n",
        "  </object>\n"
    );
    let plate = settings.find("  <plate>").unwrap();
    settings.insert_str(plate, part4);
    settings = settings.replace(
        "  </plate>",
        concat!(
            "    <model_instance>\n",
            "      <metadata key=\"object_id\" value=\"4\"/>\n",
            "      <metadata key=\"instance_id\" value=\"0\"/>\n",
            "      <metadata key=\"identify_id\" value=\"23\"/>\n",
            "    </model_instance>\n",
            "  </plate>"
        ),
    );
    set(
        &mut entries,
        "Metadata/model_settings.config",
        settings.as_bytes(),
    );
    set(
        &mut entries,
        "Metadata/layer_config_ranges.xml",
        ranges_xml(
            r#"<object id="1"><range min_z="0" max_z="10"><option opt_key="layer_height">0.1</option></range></object>"#,
        )
        .as_bytes(),
    );
    rebuild(entries)
}

fn sparse_fixture(late_tower: bool) -> Vec<u8> {
    let mut entries = entries(BASE);
    let mut config = config(&entries);
    config["wipe_tower_no_sparse_layers"] = json!("1");
    config["wipe_tower_x"] = json!(["15"]);
    config["wipe_tower_y"] = json!(["15"]);
    config["extruder_clearance_height_to_lid"] = json!("5");
    config["extruder_clearance_height_to_rod"] = json!("5");
    config["skirt_loops"] = json!("0");
    set(
        &mut entries,
        "Metadata/project_settings.config",
        &serde_json::to_vec(&config).unwrap(),
    );
    if late_tower {
        let settings =
            String::from_utf8(take(&mut entries, "Metadata/model_settings.config")).unwrap();
        set(
            &mut entries,
            "Metadata/model_settings.config",
            settings
                .replace(r#"key="extruder" value="2""#, r#"key="extruder" value="1""#)
                .as_bytes(),
        );
        set(
            &mut entries,
            "Metadata/layer_config_ranges.xml",
            ranges_xml(
                r#"<object id="1"><range min_z="8" max_z="10"><option opt_key="extruder">2</option><option opt_key="layer_height">0.2</option></range></object>"#,
            )
            .as_bytes(),
        );
    }
    rebuild(entries)
}

fn ranges_xml(inner: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><objects>{inner}</objects>")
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

fn compare_success(label: &str, input: Vec<u8>, tower: bool) {
    let (root, native, ares) = run_pair(label, &input);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_result_matches(&root);
    let reference = fs::read(root.join("native/out/plate_1.gcode")).unwrap();
    let actual = fs::read(root.join("ares/out/plate_1.gcode")).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&reference).contains(";TYPE:Prime tower"),
        tower,
        "{root:?}"
    );
    assert_eq!(
        String::from_utf8_lossy(&actual).contains(";TYPE:Prime tower"),
        tower,
        "{root:?}"
    );
}

fn assert_result_matches(root: &Path) {
    let native_result = fs::read(root.join("native/out/result.json")).unwrap();
    let ares_result = fs::read(root.join("ares/out/result.json")).unwrap();
    assert_eq!(
        crate::native_wall_clock::result_comparison_bytes(&ares_result),
        crate::native_wall_clock::result_comparison_bytes(&native_result),
        "{root:?}"
    );
}

fn assert_rejection(root: &Path, native: &Output, ares: &Output) {
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_result = fs::read(root.join("native/out/result.json")).unwrap();
    let ares_result = fs::read(root.join("ares/out/result.json")).unwrap();
    assert_eq!(
        crate::native_wall_clock::result_comparison_bytes(&ares_result),
        crate::native_wall_clock::result_comparison_bytes(&native_result),
        "{root:?}"
    );
    assert!(!root.join("ares/out/plate_1.gcode").exists(), "{root:?}");
    assert!(!root.join("native/out/plate_1.gcode").exists(), "{root:?}");
}

fn result(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn run_pair(label: &str, input: &[u8]) -> (std::path::PathBuf, Output, Output) {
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
