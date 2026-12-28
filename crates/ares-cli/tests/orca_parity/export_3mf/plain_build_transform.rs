use std::{
    fmt::Write as _,
    fs,
    io::{Cursor, Write as _},
    path::Path,
    process::Command,
};

use zip::{ZipWriter, write::SimpleFileOptions};

use super::{OrcaRunner, archive_members, compare_archive_members, geometry_3mf};
use crate::load_settings_cli::preset_files;

const IDENTITY: &str = "1 0 0 0 1 0 0 0 1 0 0 0";
const TRANSLATED: &str = "1 0 0 0 1 0 0 0 1 60 70 7";
const MIRROR_X: &str = "-1 0 0 0 1 0 0 0 1 60 70 7";
const MEMBERS: [&str; 2] = ["3D/Objects/model_1.model", "3D/3dmodel.model"];

#[test]
fn keeps_x_reflection_in_build_item() {
    check(MIRROR_X, false, false);
}

#[test]
fn corrects_local_inward_winding_under_x_reflection() {
    check(MIRROR_X, true, false);
}

#[test]
fn drops_z_reflection_using_transformed_minimum() {
    check("1 0 0 0 1 0 0 0 -1 60 70 7", false, false);
}

#[test]
fn composes_quarter_turn_with_local_center() {
    check("0 1 0 -1 0 0 0 0 1 60 70 7", false, false);
}

#[test]
fn keeps_nonuniform_scale_in_build_item() {
    check("2 0 0 0 0.5 0 0 0 2 60 70 7", false, false);
}

#[test]
fn uses_identity_instance_for_singular_build_matrix() {
    check("0 0 0 0 1 0 0 0 1 60 70 7", false, true);
}

#[test]
fn places_identity_build_item() {
    check(IDENTITY, false, false);
}

#[test]
fn keeps_translated_outward_mesh() {
    check(TRANSLATED, false, false);
}

#[test]
fn corrects_translated_inward_mesh() {
    check(TRANSLATED, true, false);
}

#[test]
fn plain_auto_drop_item_and_metadata_flags_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, item, metadata, presets) in [
        ("item-off-no-presets", "0", None, false),
        ("item-off-presets", "0", None, true),
        ("metadata-on-wins", "0", Some("1"), false),
        ("metadata-off-wins", "1", Some("0"), true),
    ] {
        check_auto_drop(&runner, label, item, metadata, presets);
    }
}

fn check_auto_drop(
    runner: &OrcaRunner,
    label: &str,
    item_auto_drop: &str,
    metadata_auto_drop: Option<&str>,
    with_presets: bool,
) {
    let root = runner.work_dir().join(format!("plain-auto-drop-{label}"));
    fs::create_dir_all(&root).unwrap();
    let presets = preset_files(&root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let mut outputs = Vec::new();
    for (side, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let dir = root.join(side);
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::write(
            dir.join("model.3mf"),
            auto_drop_3mf(item_auto_drop, metadata_auto_drop),
        )
        .unwrap();
        let mut command = Command::new(bin);
        command
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "o.3mf", "--outputdir", "out"]);
        if with_presets {
            command
                .args(["--load-settings", &presets[..2].join(";")])
                .args(["--load-filaments", &presets[2]]);
        }
        command.arg("model.3mf");
        let result = crate::runner::native_command::output(&mut command);
        assert!(
            result.status.success(),
            "{label} {side}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        outputs.push(archive_members(&dir.join("out/o.3mf")));
    }
    if metadata_auto_drop.is_some() {
        let object_auto_drop = |members: &[(String, Vec<u8>)]| {
            let text = std::str::from_utf8(
                &members
                    .iter()
                    .find(|(name, _)| name == "Metadata/model_settings.config")
                    .unwrap()
                    .1,
            )
            .unwrap();
            text.lines()
                .find(|line| line.trim_start().starts_with("<object "))
                .unwrap()
                .to_owned()
        };
        assert_eq!(
            object_auto_drop(&outputs[1]),
            object_auto_drop(&outputs[0]),
            "{root:?}"
        );
    } else {
        compare_archive_members(&outputs[0], &outputs[1], &root);
    }
}

fn auto_drop_3mf(item_auto_drop: &str, metadata_auto_drop: Option<&str>) -> Vec<u8> {
    let mut model = String::from(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" type="model" name="model"><mesh><vertices>"#,
    );
    for [x, y, z] in [[2, 3, 5], [14, 3, 5], [2, 11, 5], [2, 3, 12]] {
        write!(model, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#).unwrap();
    }
    model.push_str(
        r#"</vertices><triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/></triangles></mesh></object></resources><build>"#,
    );
    write!(
        model,
        r#"<item objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 5" auto_drop="{item_auto_drop}"/>"#
    )
    .unwrap();
    model.push_str("</build></model>");
    let members = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#.to_owned(),
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#.to_owned(),
        ),
        ("3D/3dmodel.model", model),
    ];
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in members {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    if let Some(auto_drop) = metadata_auto_drop {
        zip.start_file(
            "Metadata/model_settings.config",
            SimpleFileOptions::default(),
        )
        .unwrap();
        write!(
            zip,
            r#"<?xml version="1.0" encoding="UTF-8"?><config><object id="1" auto_drop="{auto_drop}"><metadata key="name" value="model"/></object></config>"#
        )
        .unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn check(transform: &str, inward: bool, expect_identity_fallback: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    let presets = preset_files(dir, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let machine_process = presets[..2].join(";");
    let export = |bin: &Path, archive: &str| {
        let result = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args([
                    "--load-settings",
                    &machine_process,
                    "--load-filaments",
                    &presets[2],
                    "--arrange",
                    "0",
                    "--orient",
                    "0",
                    "--export-3mf",
                    archive,
                    "model.3mf",
                ]),
        );
        assert!(
            result.status.success(),
            "{archive} failed with {} in {}: {}",
            result.status,
            dir.display(),
            String::from_utf8_lossy(&result.stderr)
        );
        let mut members = archive_members(&dir.join(archive));
        MEMBERS.map(|name| {
            let index = members.iter().position(|(key, _)| key == name).unwrap();
            members.swap_remove(index).1
        })
    };
    let input = dir.join("model.3mf");
    let fixture = tetrahedron(transform, inward);
    fs::write(&input, &fixture).unwrap();
    let native = export(runner.bin(), "native.3mf");
    if expect_identity_fallback {
        fs::write(&input, tetrahedron(IDENTITY, inward)).unwrap();
        let identity = export(runner.bin(), "native-identity.3mf");
        assert_members(&identity, &native, dir);
        fs::write(&input, &fixture).unwrap();
    }
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares.3mf");
    assert_members(&native, &ares, dir);
}

fn assert_members(expected: &[Vec<u8>; 2], actual: &[Vec<u8>; 2], dir: &Path) {
    for ((name, expected), actual) in MEMBERS.into_iter().zip(expected).zip(actual) {
        let first_diff = expected.iter().zip(actual).position(|(a, b)| a != b);
        assert!(
            expected == actual,
            "{name} differs at byte {first_diff:?} (expected {} bytes, found {} bytes) in {}",
            expected.len(),
            actual.len(),
            dir.display()
        );
    }
}

fn tetrahedron(transform: &str, inward: bool) -> Vec<u8> {
    let mut model = String::from(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" type="model" name="model"><mesh><vertices>"#,
    );
    for [x, y, z] in [[2, 3, 5], [14, 3, 5], [2, 11, 5], [2, 3, 12]] {
        write!(model, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#).unwrap();
    }
    model.push_str("</vertices><triangles>");
    for [v1, mut v2, mut v3] in [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]] {
        if inward {
            std::mem::swap(&mut v2, &mut v3);
        }
        write!(model, r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#).unwrap();
    }
    write!(model, r#"</triangles></mesh></object></resources><build><item objectid="1" transform="{transform}"/></build></model>"#).unwrap();
    geometry_3mf(&model)
}
