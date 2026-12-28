use std::{fmt::Write as _, fs, io::Write as _, path::Path, process::Command};

use super::{OrcaRunner, archive_members, compare_archive_members};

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
         <triangle v1=\"0\" v2=\"2\" v3=\"1\" face_property=\"x\"/><triangle v1=\"0\" v2=\"3\" v3=\"2\"/>\
         <triangle v1=\"4\" v2=\"5\" v3=\"6\"/><triangle v1=\"4\" v2=\"6\" v3=\"7\"/>\
         <triangle v1=\"0\" v2=\"1\" v3=\"5\"/><triangle v1=\"0\" v2=\"5\" v3=\"4\"/>\
         <triangle v1=\"1\" v2=\"2\" v3=\"6\"/><triangle v1=\"1\" v2=\"6\" v3=\"5\"/>\
         <triangle v1=\"2\" v2=\"3\" v3=\"7\"/><triangle v1=\"2\" v2=\"7\" v3=\"6\"/>\
         <triangle v1=\"3\" v2=\"0\" v3=\"4\"/><triangle v1=\"3\" v2=\"4\" v3=\"7\"/>\
         </triangles></mesh>",
    );
    mesh
}

fn duplicate_rels_input() -> Vec<u8> {
    let mesh = cube_mesh();
    let model = format!(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" name="cube">{mesh}</object></resources><build><item objectid="1"/></build></model>"#
    );
    let members = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/><Relationship Target="/3D/bogus.model" Id="rel-2" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        ("3D/3dmodel.model", model.as_str()),
    ];
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in members {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Split object members are written by a parallel loop upstream
/// (`bbs_3mf.cpp:7472`), so sort only that block, as in `plain_multi`.
fn sorted_object_block(mut members: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let mut block: Vec<(String, Vec<u8>)> = members
        .iter()
        .filter(|(name, _)| name.starts_with("3D/Objects/"))
        .cloned()
        .collect();
    block.sort_by(|left, right| left.0.cmp(&right.0));
    let mut block = block.into_iter();
    for member in &mut members {
        if member.0.starts_with("3D/Objects/") {
            *member = block.next().expect("object member count");
        }
    }
    members
}

#[test]
fn unsliced_plain_duplicate_relationship_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    fs::write(dir.join("model.3mf"), duplicate_rels_input()).unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--export-3mf", "export.3mf", "model.3mf"]),
        )
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = sorted_object_block(archive_members(&path));
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(
        &expected,
        &sorted_object_block(archive_members(&path)),
        &path,
    );
}

#[test]
fn unsliced_plain_extra_model_without_root_rels_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    fs::write(dir.join("model.3mf"), duplicate_rels_input()).unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--export-3mf", "export.3mf", "model.3mf"]),
        )
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = sorted_object_block(archive_members(&path));
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(
        &expected,
        &sorted_object_block(archive_members(&path)),
        &path,
    );
}
