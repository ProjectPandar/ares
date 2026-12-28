use std::{fs, io::Write, path::Path, process::Command};

use super::OrcaRunner;

fn empty_mesh_3mf() -> Vec<u8> {
    let model = r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" name="empty"><mesh><vertices/><triangles/></mesh></object></resources><build><item objectid="1"/></build></model>"#;
    let entries = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        ("3D/3dmodel.model", model),
    ];
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in entries {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

type RunSide = (Option<i32>, Vec<u8>, Vec<u8>, Vec<(String, Vec<u8>)>);

fn run_side(bin: &Path, dir: &Path, args: &[&str]) -> RunSide {
    fs::create_dir_all(dir.join("out")).unwrap();
    fs::write(dir.join("model.3mf"), empty_mesh_3mf()).unwrap();
    let output = Command::new(bin)
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--debug", "0", "--outputdir", "out"])
        .args(args)
        .arg("model.3mf")
        .output()
        .unwrap();
    let mut files = Vec::new();
    for (relative, root) in [("out", dir.join("out")), ("stls", dir.join("stls"))] {
        if !root.exists() {
            continue;
        }
        let mut stack = vec![root];
        while let Some(current) = stack.pop() {
            for entry in fs::read_dir(&current).unwrap() {
                collect_entry(dir, relative, entry.unwrap().path(), &mut stack, &mut files);
            }
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    (output.status.code(), output.stdout, output.stderr, files)
}

fn collect_entry(
    dir: &Path,
    relative: &str,
    path: std::path::PathBuf,
    stack: &mut Vec<std::path::PathBuf>,
    files: &mut Vec<(String, Vec<u8>)>,
) {
    if path.is_dir() {
        stack.push(path);
        return;
    }
    if !path.is_file() {
        return;
    }
    let rel = path
        .strip_prefix(dir)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    if relative == "out" || rel.starts_with("stls/") {
        files.push((rel, fs::read(&path).unwrap()));
    }
}

fn compare_case(runner: &OrcaRunner, label: &str, args: &[&str], stl_path: &str) {
    let root = runner.work_dir().join(label);
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    let native = run_side(runner.bin(), &native_dir, args);
    let ares = run_side(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_dir, args);
    assert_eq!(native.0, Some(0), "Native exit for {label}");
    assert_eq!(
        ares.0,
        native.0,
        "Ares exit for {label}: {}",
        String::from_utf8_lossy(&ares.2)
    );
    assert_eq!(ares.1, native.1, "stdout for {label}");
    assert_eq!(ares.2, native.2, "stderr for {label}");
    assert_eq!(
        ares.3.iter().map(|(name, _)| name).collect::<Vec<_>>(),
        native.3.iter().map(|(name, _)| name).collect::<Vec<_>>(),
        "artifact paths for {label}"
    );
    let stl = native
        .3
        .iter()
        .find(|(name, _)| name == stl_path)
        .unwrap_or_else(|| panic!("Native missing {stl_path} for {label}"))
        .1
        .clone();
    assert_eq!(stl.len(), 84, "Native STL size for {label}");
    assert_eq!(
        ares.3
            .iter()
            .find(|(name, _)| name == stl_path)
            .unwrap_or_else(|| panic!("Ares missing {stl_path} for {label}"))
            .1,
        stl,
        "STL bytes for {label}"
    );
    for (name, expected) in &native.3 {
        let actual = ares
            .3
            .iter()
            .find(|(candidate, _)| candidate == name)
            .unwrap();
        if name.ends_with(".json") {
            assert_eq!(
                crate::native_wall_clock::result_comparison_bytes(expected),
                crate::native_wall_clock::result_comparison_bytes(&actual.1),
                "result bytes for {label}"
            );
        }
    }
}

#[test]
fn plain_empty_mesh_export_stl_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_case(
        &runner,
        "empty-mesh-stl",
        &["--export-stl"],
        "out/stl/obj_1_empty.stl",
    );
    compare_case(
        &runner,
        "empty-mesh-stls",
        &["--export-stls", "stls"],
        "stls/obj_1_empty.stl",
    );
}
