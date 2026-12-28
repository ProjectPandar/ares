use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use super::{OrcaRunner, archive_members, compare_archive_members};
use crate::runner::repo_root;

const MEMBERS: [&str; 5] = [
    "Metadata/brim_ear_points.txt",
    "Metadata/custom_gcode_per_layer.xml",
    "Metadata/cut_information.xml",
    "Metadata/layer_config_ranges.xml",
    "Metadata/layer_heights_profile.txt",
];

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
        mesh.push_str(&format!(r#"<vertex x="{x}" y="{y}" z="{z}"/>"#));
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

fn fixture_member(fixture: &str, name: &str) -> Vec<u8> {
    let bytes = fs::read(repo_root().join(fixture)).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut member = zip.by_name(name).unwrap();
    let mut out = Vec::new();
    member.read_to_end(&mut out).unwrap();
    out
}

fn members_input() -> Vec<u8> {
    let model = format!(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" name="cube">{}</object></resources><build><item objectid="1"/></build></model>"#,
        cube_mesh()
    );
    let mut entries = vec![
        (
            "[Content_Types].xml".to_owned(),
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#
                .to_owned(),
        ),
        (
            "_rels/.rels".to_owned(),
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#
                .to_owned(),
        ),
        ("3D/3dmodel.model".to_owned(), model),
    ];
    for (fixture, name) in [
        (
            "tests/parity/object-layer-profiles/ramp.3mf",
            "Metadata/layer_heights_profile.txt",
        ),
        (
            "tests/parity/object-layer-ranges/density.3mf",
            "Metadata/layer_config_ranges.xml",
        ),
        (
            "tests/parity/brim-flow-ratio-state/target.3mf",
            "Metadata/brim_ear_points.txt",
        ),
        (
            "tests/parity/export-stl-saved-project/saved-cut.3mf",
            "Metadata/cut_information.xml",
        ),
        (
            "tests/parity/custom-gcode-overview/overview.3mf",
            "Metadata/custom_gcode_per_layer.xml",
        ),
    ] {
        entries.push((
            name.to_owned(),
            String::from_utf8(fixture_member(fixture, name)).unwrap(),
        ));
    }
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in entries {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn export_route(runner: &OrcaRunner, label: &str, several: bool) {
    let dir = runner.work_dir().join(label);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("model.3mf"), members_input()).unwrap();
    if several {
        fs::copy(
            repo_root().join("tests/parity/cube10.stl"),
            dir.join("cube10.stl"),
        )
        .unwrap();
    }
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        let mut command = Command::new(bin);
        command
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf", "model.3mf"]);
        if several {
            command.arg("cube10.stl");
        }
        command.output().unwrap()
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    for member in MEMBERS {
        if several && member == "Metadata/custom_gcode_per_layer.xml" {
            continue;
        }
        assert!(
            expected.iter().any(|(name, _)| name == member),
            "Native missing {member} in {}",
            dir.display()
        );
    }
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "Ares export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    let actual = archive_members(&path);
    for member in MEMBERS {
        if several && member == "Metadata/custom_gcode_per_layer.xml" {
            continue;
        }
        assert!(
            actual.iter().any(|(name, _)| name == member),
            "Ares missing {member} in {}",
            dir.display()
        );
    }
    compare_archive_members(&expected, &actual, &path);
}

#[test]
fn plain_stored_members_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    export_route(&runner, "members-unsliced", false);
    export_route(&runner, "members-several", true);
}
