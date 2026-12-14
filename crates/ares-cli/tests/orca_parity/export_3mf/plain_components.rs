use std::{fmt::Write as _, fs, path::Path, process::Command};

use super::{OrcaRunner, archive_members, compare_archive_members, geometry_3mf};
use crate::runner::repo_root;

const TRANSLATE_A: &str = "1 0 0 0 1 0 0 0 1 10 20 0";
const TRANSLATE_B: &str = "1 0 0 0 1 0 0 0 1 30 20 0";
const ROTATE: &str = "0 1 0 -1 0 0 0 0 1 40 50 0";
const COMPONENT_SHIFT: &str = "1 0 0 0 1 0 0 0 1 5 6 7";
const NESTED_SHIFT: &str = "1 0 0 0 1 0 0 0 1 1 2 3";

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

fn mesh_object(id: u32, name: &str) -> String {
    format!(
        r#"<object id="{id}" name="{name}">{}</object>"#,
        cube_mesh()
    )
}

fn component(objectid: u32, transform: &str) -> String {
    format!(r#"<component objectid="{objectid}" transform="{transform}"/>"#)
}

fn components_object(id: u32, name: &str, components: &[String]) -> String {
    format!(
        r#"<object id="{id}" name="{name}"><components>{}</components></object>"#,
        components.concat()
    )
}

fn item(objectid: u32, transform: Option<&str>) -> String {
    match transform {
        Some(transform) => format!(r#"<item objectid="{objectid}" transform="{transform}"/>"#),
        None => format!(r#"<item objectid="{objectid}"/>"#),
    }
}

fn generated_3mf(objects: &[String], items: &[String]) -> Vec<u8> {
    let model = format!(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>{}</resources><build>{}</build></model>"#,
        objects.concat(),
        items.concat()
    );
    geometry_3mf(&model)
}

fn generated_input(base: &str) -> Vec<u8> {
    match base {
        "gen-repeated2.3mf" => generated_3mf(
            &[mesh_object(1, "cube")],
            &[item(1, Some(TRANSLATE_A)), item(1, Some(TRANSLATE_B))],
        ),
        "gen-repeated2-identity.3mf" => {
            generated_3mf(&[mesh_object(1, "cube")], &[item(1, None), item(1, None)])
        }
        "gen-repeated3-rot.3mf" => generated_3mf(
            &[mesh_object(1, "cube")],
            &[
                item(1, Some(TRANSLATE_A)),
                item(1, Some(TRANSLATE_B)),
                item(1, Some(ROTATE)),
            ],
        ),
        "gen-comp-single.3mf" => generated_3mf(
            &[
                mesh_object(1, "cube"),
                components_object(2, "comp", &[component(1, COMPONENT_SHIFT)]),
            ],
            &[item(2, None)],
        ),
        "gen-comp-single-rotcomp.3mf" => generated_3mf(
            &[
                mesh_object(1, "cube"),
                components_object(2, "comp", &[component(1, ROTATE)]),
            ],
            &[item(2, None)],
        ),
        "gen-comp-single-rotitem.3mf" => generated_3mf(
            &[
                mesh_object(1, "cube"),
                components_object(2, "comp", &[component(1, COMPONENT_SHIFT)]),
            ],
            &[item(2, Some(ROTATE))],
        ),
        "gen-comp-nested.3mf" => generated_3mf(
            &[
                mesh_object(1, "cube"),
                components_object(2, "inner", &[component(1, COMPONENT_SHIFT)]),
                components_object(3, "outer", &[component(2, NESTED_SHIFT)]),
            ],
            &[item(3, None)],
        ),
        "gen-unreferenced-object.3mf" => generated_3mf(
            &[mesh_object(1, "cube"), mesh_object(2, "beta")],
            &[item(1, None)],
        ),
        _ => unreachable!("unknown generated input {base}"),
    }
}

fn check(base: &str, corpus: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    if corpus {
        fs::copy(
            repo_root()
                .join("tests/parity/three-mf-geometry-import")
                .join(base),
            dir.join(base),
        )
        .unwrap();
    } else {
        fs::write(dir.join(base), generated_input(base)).unwrap();
    }
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        Command::new(bin)
            .current_dir(dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf", base])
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
fn unsliced_plain_components_other_matches_native() {
    check("other-components-instances.3mf", true);
}

#[test]
fn unsliced_plain_components_prusa_matches_native() {
    check("prusa-components-instances.3mf", true);
}

#[test]
fn unsliced_plain_components_prusa_future_matches_native() {
    check("prusa-future-format.3mf", true);
}

#[test]
fn unsliced_plain_components_prusa_versioned_matches_native() {
    check("prusa-versioned-components.3mf", true);
}

#[test]
fn unsliced_plain_repeated_items_matches_native() {
    check("gen-repeated2.3mf", false);
}

#[test]
fn unsliced_plain_repeated_items_identity_matches_native() {
    check("gen-repeated2-identity.3mf", false);
}

#[test]
fn unsliced_plain_repeated_items_rotated_matches_native() {
    check("gen-repeated3-rot.3mf", false);
}

#[test]
fn unsliced_plain_components_single_matches_native() {
    check("gen-comp-single.3mf", false);
}

#[test]
fn unsliced_plain_components_single_rotated_component_matches_native() {
    check("gen-comp-single-rotcomp.3mf", false);
}

#[test]
fn unsliced_plain_components_single_rotated_item_matches_native() {
    check("gen-comp-single-rotitem.3mf", false);
}

#[test]
fn unsliced_plain_components_nested_matches_native() {
    check("gen-comp-nested.3mf", false);
}

#[test]
fn unsliced_plain_unreferenced_object_matches_native() {
    check("gen-unreferenced-object.3mf", false);
}

#[test]
fn unsliced_plain_multi_arrange_disabled_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    fs::copy(
        repo_root().join("tests/parity/export-stl-plain-raw/multi.3mf"),
        dir.join("multi.3mf"),
    )
    .unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        Command::new(bin)
            .current_dir(dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--arrange", "0", "--export-3mf", "export.3mf", "multi.3mf"])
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
