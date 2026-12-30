use crate::runner::native_command::Command;
use std::{fmt::Write as _, fs, path::Path};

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

fn pid_input(prefix: &str) -> Vec<u8> {
    let mesh = cube_mesh();
    let model = format!(
        r##"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:m="http://schemas.microsoft.com/3dmanufacturing/material/2015/02"><resources><{prefix}colorgroup id="1"><{prefix}color color="#FF0000"/></{prefix}colorgroup><{prefix}colorgroup id="2"><{prefix}color color="#0000FF"/></{prefix}colorgroup><object id="1" name="alpha" pid="1">{mesh}</object><object id="2" name="beta" pid="2">{mesh}</object></resources><build><item objectid="1"/><item objectid="2"/></build></model>"##
    );
    geometry_3mf(&model)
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
fn unsliced_plain_pid_colorgroups_matches_native() {
    check_pid("prefixed", pid_input("m:"));
}

#[test]
fn unprefixed_plain_colorgroup_is_ignored_like_native() {
    check_pid("unprefixed", pid_input(""));
}

fn check_pid(label: &str, input: Vec<u8>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir().join(format!("plain-pid-{label}"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("model.3mf"), input).unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        Command::new(bin)
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf", "model.3mf"])
            .output()
            .unwrap()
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
