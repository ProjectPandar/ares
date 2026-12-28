#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::{Command, Output},
};

use serde_json::{Value, json};

const BBL: &[u8] = include_bytes!("../../../../../tests/parity/bbl-type1-tower/enabled.3mf");
const DETAIL: &str = "The relative position of the model and the prime tower does not meet the requirements of the \"No sparse layers\" feature. Please adjust their relative positions, lower the model height, or turn off \"No sparse layers\".";
const RESULT_MESSAGE: &str = "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.";
const SPARSE_PARTS: &str = r#"
    <part id="5" subtype="normal_part">
      <metadata key="name" value="cube1.stl"/>
      <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>
      <metadata key="source_file" value="cube1.stl"/>
      <metadata key="source_object_id" value="0"/>
      <metadata key="source_volume_id" value="1"/>
      <metadata key="extruder" value="1"/>
    </part>
    <part id="7" subtype="normal_part">
      <metadata key="name" value="cube1.stl"/>
      <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>
      <metadata key="source_file" value="cube1.stl"/>
      <metadata key="source_object_id" value="0"/>
      <metadata key="source_volume_id" value="2"/>
      <metadata key="extruder" value="2"/>
    </part>"#;

#[test]
fn compacted_post_plan_actual_clearance_rejects_like_native() {
    rejects_like_native(
        "compacted-post-plan-reject",
        &sparse_fixture("90", "50", "105"),
    );
}

#[test]
fn compacted_post_plan_clear_layout_matches_native() {
    matches_native(
        "compacted-post-plan-clear",
        &sparse_fixture("0", "30", "30"),
    );
}

fn sparse_fixture(rotation: &str, x: &str, y: &str) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(BBL)).unwrap();
    let mut entries = Vec::new();
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        entries.push((member.name().to_owned(), bytes, member.compression()));
    }
    let cube = entries
        .iter()
        .find(|(name, _, _)| name == "3D/Objects/cube1.stl_2.model")
        .unwrap()
        .1
        .clone();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, mut bytes, compression) in entries {
        match name.as_str() {
            "Metadata/project_settings.config" => {
                let mut config: Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(config["wipe_tower_no_sparse_layers"], "0");
                assert_eq!(config["wipe_tower_rotation_angle"], "0");
                assert_eq!(config["wipe_tower_x"], json!(["15"]));
                assert_eq!(config["wipe_tower_y"], json!(["220"]));
                config["wipe_tower_no_sparse_layers"] = json!("1");
                config["wipe_tower_rotation_angle"] = json!(rotation);
                config["wipe_tower_x"] = json!([x]);
                config["wipe_tower_y"] = json!([y]);
                bytes = serde_json::to_vec(&config).unwrap();
            }
            "3D/3dmodel.model" => {
                let mut text = String::from_utf8(bytes).unwrap();
                let old = r#"<component p:path="/3D/Objects/cube1.stl_2.model" objectid="3" p:UUID="00020000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>"#;
                let new = concat!(
                    r#"<component p:path="/3D/Objects/cube1.stl_2.model" objectid="3" p:UUID="00010000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 0.1 0 0 -4.5"/>"#,
                    "\n   ",
                    r#"<component p:path="/3D/Objects/cube1-mid.model" objectid="5" p:UUID="00010001-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 0.8 0 0 0"/>"#,
                    "\n   ",
                    r#"<component p:path="/3D/Objects/cube1-top.model" objectid="7" p:UUID="00010002-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 0.1 0 0 4.5"/>"#,
                );
                assert_eq!(text.matches(old).count(), 1);
                text = text.replace(old, new);
                bytes = text.into_bytes();
            }
            "Metadata/model_settings.config" => {
                let mut text = String::from_utf8(bytes).unwrap();
                let marker = "  <object id=\"4\">";
                assert_eq!(text.matches(marker).count(), 1);
                let start = text.find(marker).unwrap();
                let end = start + text[start..].find("\n  </object>").unwrap();
                text.insert_str(end, SPARSE_PARTS);
                bytes = text.into_bytes();
            }
            "3D/_rels/3dmodel.model.rels" => {
                let mut text = String::from_utf8(bytes).unwrap();
                let old = "</Relationships>";
                assert_eq!(text.matches(old).count(), 1);
                let new = concat!(
                    " <Relationship Target=\"/3D/Objects/cube1-mid.model\" Id=\"rel-3\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n",
                    " <Relationship Target=\"/3D/Objects/cube1-top.model\" Id=\"rel-4\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n",
                    "</Relationships>",
                );
                text = text.replace(old, new);
                bytes = text.into_bytes();
            }
            _ => {}
        }
        write_member(&mut output, &name, &bytes, compression);
    }
    let cube = String::from_utf8(cube).unwrap();
    let old = r#"id="3" p:UUID="00020000-81cb-4c03-9d28-80fed5dfa1dc""#;
    assert_eq!(cube.matches(old).count(), 1);
    for (name, id, uuid) in [
        (
            "3D/Objects/cube1-mid.model",
            "5",
            "00050000-81cb-4c03-9d28-80fed5dfa1dc",
        ),
        (
            "3D/Objects/cube1-top.model",
            "7",
            "00070000-81cb-4c03-9d28-80fed5dfa1dc",
        ),
    ] {
        let model = cube.replace(old, &format!("id=\"{id}\" p:UUID=\"{uuid}\""));
        write_member(
            &mut output,
            name,
            model.as_bytes(),
            zip::CompressionMethod::Deflated,
        );
    }
    output.finish().unwrap().into_inner()
}

fn write_member(
    output: &mut zip::ZipWriter<Cursor<Vec<u8>>>,
    name: &str,
    bytes: &[u8],
    compression: zip::CompressionMethod,
) {
    output
        .start_file(
            name,
            zip::write::SimpleFileOptions::default().compression_method(compression),
        )
        .unwrap();
    output.write_all(bytes).unwrap();
}

fn rejects_like_native(label: &str, input: &[u8]) {
    let (root, native, ares) = run_pair(label, input);
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    assert_eq!(
        native.stdout, b"run found error, return -100, exit...\n",
        "{root:?}"
    );
    assert_eq!(native.stderr, format!("{DETAIL}\n").as_bytes(), "{root:?}");
    let native_result_path = root.join("native/cwd/out/result.json");
    let native_result: Value =
        serde_json::from_slice(&fs::read(&native_result_path).unwrap()).unwrap();
    assert_eq!(native_result["return_code"], -100, "{root:?}");
    assert_eq!(native_result["error_string"], RESULT_MESSAGE, "{root:?}");
    assert!(
        !root.join("native/cwd/out/plate_1.gcode").exists(),
        "{root:?}"
    );

    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit differs: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );
    use crate::native_wall_clock::result_comparison_bytes;
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_result_path).unwrap()),
        "result differs: {root:?}"
    );
    assert!(
        !root.join("ares/cwd/out/plate_1.gcode").exists(),
        "{root:?}"
    );
}

fn matches_native(label: &str, input: &[u8]) {
    let (root, native, ares) = run_pair(label, input);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );
    use crate::native_wall_clock::result_comparison_bytes;
    let native_result = fs::read(root.join("native/cwd/out/result.json")).unwrap();
    let ares_result = fs::read(root.join("ares/cwd/out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_result),
        result_comparison_bytes(&native_result),
        "result differs: {root:?}"
    );
    let native_gcode = fs::read(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(root.join("ares/cwd/out/plate_1.gcode")).unwrap();
    assert!(!native_gcode.is_empty(), "{root:?}");
    crate::golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}

fn run_pair(label: &str, input: &[u8]) -> (std::path::PathBuf, Output, Output) {
    let runner = crate::runner::OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let path = root.join("input.3mf");
    fs::write(&path, input).unwrap();
    let argv: Vec<OsString> = [
        "--debug",
        "2",
        "--slice",
        "1",
        "--outputdir",
        "out",
        path.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(
        runner.bin(),
        &root,
        "native",
        crate::runner::application::native_arguments(
            argv.iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect(),
        )
        .unwrap()
        .into_iter()
        .map(OsString::from)
        .collect(),
    );
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        argv.clone(),
    );
    (root, native, ares)
}

fn run(bin: &Path, root: &Path, engine: &str, argv: Vec<OsString>) -> Output {
    let work = root.join(engine);
    let cwd = work.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    let tmp = work.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", &tmp)
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(&argv),
    );
    fs::write(work.join("stdout"), &output.stdout).unwrap();
    fs::write(work.join("stderr"), &output.stderr).unwrap();
    output
}

fn inventory(cwd: &Path) -> Vec<String> {
    fn visit(cwd: &Path, dir: &Path, paths: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let relative = path.strip_prefix(cwd).unwrap().to_str().unwrap();
            if entry.file_type().unwrap().is_dir() {
                paths.push(format!("{relative}/"));
                visit(cwd, &path, paths);
            } else {
                paths.push(relative.to_owned());
            }
        }
    }
    let mut paths = Vec::new();
    visit(cwd, cwd, &mut paths);
    paths.sort_unstable();
    paths
}
