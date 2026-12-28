use std::{
    fmt::Write as _,
    fs,
    io::{Cursor, Write},
    path::Path,
    process::Command,
};

use super::{OrcaRunner, archive_members, compare_archive_members, geometry_3mf};

fn cube_mesh() -> String {
    let mut mesh = String::from("<mesh><vertices>");
    for [x, y, z] in [
        [0, 0, 0],
        [10, 0, 0],
        [10, 10, 0],
        [0, 10, 0],
        [0, 0, 10],
        [10, 0, 10],
        [10, 10, 10],
        [0, 10, 10],
    ] {
        write!(mesh, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#).unwrap();
    }
    mesh.push_str(
        "</vertices><triangles>\
         <triangle v1=\"0\" v2=\"2\" v3=\"1\"/><triangle v1=\"0\" v2=\"3\" v3=\"2\"/>\
         <triangle v1=\"4\" v2=\"5\" v3=\"6\"/><triangle v1=\"4\" v2=\"6\" v3=\"7\"/>\
         <triangle v1=\"0\" v2=\"1\" v3=\"5\"/><triangle v1=\"0\" v2=\"5\" v3=\"4\"/>\
         <triangle v1=\"1\" v2=\"2\" v3=\"6\"/><triangle v1=\"1\" v2=\"6\" v3=\"5\"/>\
         <triangle v1=\"2\" v2=\"3\" v3=\"7\"/><triangle v1=\"2\" v2=\"7\" v3=\"6\"/>\
         <triangle v1=\"3\" v2=\"0\" v3=\"4\"/><triangle v1=\"3\" v2=\"4\" v3=\"7\"/>\
         </triangles></mesh>",
    );
    mesh
}

fn item_path_input() -> Vec<u8> {
    let model = format!(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06"><resources><object id="1" name="cube">{}</object></resources><build><item p:path="/3D/3dmodel.model" objectid="1"/></build></model>"#,
        cube_mesh()
    );
    geometry_3mf(&model)
}

fn external_item_path_input() -> Vec<u8> {
    let root = r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p"><resources/><build><item p:path="/3D/Objects/part.model" objectid="5"/></build></model>"#;
    let part = format!(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="5" name="cube">{}</object></resources><build/></model>"#,
        cube_mesh()
    );
    let entries = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        (
            "3D/_rels/3dmodel.model.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/Objects/part.model" Id="rel-2" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        ("3D/3dmodel.model", root),
        ("3D/Objects/part.model", part.as_str()),
    ];
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in entries {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn export(
    runner: &OrcaRunner,
    dir: &Path,
    bin: &Path,
    input: &[u8],
) -> (Option<i32>, Vec<(String, Vec<u8>)>) {
    fs::write(dir.join("model.3mf"), input).unwrap();
    let path = dir.join("export.3mf");
    let _ = fs::remove_file(&path);
    let output = Command::new(bin)
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--debug", "0", "--export-3mf", "export.3mf", "model.3mf"])
        .output()
        .unwrap();
    let members = if output.status.success() {
        archive_members(&path)
    } else {
        Vec::new()
    };
    (output.status.code(), members)
}

#[test]
fn unsliced_plain_item_path_refused_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    let invoke = |bin: &Path| {
        fs::write(dir.join("model.3mf"), item_path_input()).unwrap();
        Command::new(bin)
            .current_dir(dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf", "model.3mf"])
            .output()
            .unwrap()
    };
    let native = invoke(runner.bin());
    assert!(
        !native.status.success(),
        "Native unexpectedly accepted the item-path input in {}",
        dir.display()
    );
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        !ares.status.success(),
        "Ares accepted the item-path input Native refuses in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
}

#[test]
fn unsliced_plain_external_item_path_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir().join("external-item-path");
    fs::create_dir_all(&dir).unwrap();
    let input = external_item_path_input();
    let (native_code, expected) = export(&runner, &dir, runner.bin(), &input);
    assert_eq!(
        native_code,
        Some(0),
        "Native export failed in {}",
        dir.display()
    );
    let (ares_code, actual) = export(&runner, &dir, Path::new(env!("CARGO_BIN_EXE_ares")), &input);
    assert_eq!(
        ares_code,
        native_code,
        "Ares export failed in {}",
        dir.display()
    );
    compare_archive_members(&expected, &actual, &dir.join("export.3mf"));
}
