use std::{
    fs,
    io::{Cursor, Read, Write},
    process::Command,
};

use super::{OrcaRunner, VendorProfiles, export};
use crate::runner::{native_api_cli::NativeCase, repo_root};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[test]
fn stock_tiq8_skirt_follows_the_shrinkage_compensated_cube() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, actual) = slice_centered_tiq8(&runner, "tiq8-skirt-");
    let (native_start, native_moves) = skirt(&native.native);
    let (ares_start, ares_moves) = skirt(&actual);
    assert_eq!(
        ares_start, native_start,
        "skirt travel at {:?}",
        native.root
    );
    assert_eq!(ares_moves.len(), native_moves.len(), "{:?}", native.root);
    for (actual, expected) in ares_moves.into_iter().zip(native_moves) {
        assert_eq!(actual, expected, "skirt extrusion at {:?}", native.root);
    }
}

#[test]
fn stock_tiq8_travel_from_brim_wipe_to_outer_wall_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, actual) = slice_centered_tiq8(&runner, "tiq8-brim-travel-");
    assert_eq!(
        post_brim_wipe_travel(&actual),
        post_brim_wipe_travel(&native.native),
        "post-brim wipe travel at {:?}",
        native.root
    );
}

fn post_brim_wipe_travel(gcode: &str) -> Vec<&str> {
    let (before_wall, _) = gcode.split_once(";TYPE:Outer wall\n").unwrap();
    let (_, brim) = before_wall.split_once(";TYPE:Brim\n").unwrap();
    let (_, after_wipe) = brim.rsplit_once(";WIPE_END\n").unwrap();
    let moves = after_wipe
        .lines()
        .filter(|line| line.starts_with("G1 ") && (line.contains(" X") || line.contains(" Y")))
        .collect::<Vec<_>>();
    assert!(!moves.is_empty());
    moves
}

const CUBE_TRANSFORM: &str = "1 0 0 0 1 0 0 0 1 250 200 5";
const TALL_BOX_TRANSFORM: &str = "1 0 0 0 1 0 0 0 2 250 200 10";

#[test]
fn stock_tiq8_z_shrinkage_adds_the_last_layer_of_a_tall_box() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = tiq8_project(&runner, TALL_BOX_TRANSFORM, None);
    NativeCase::slice_live(&runner, &project, "tiq8-tall-box-")
        .compare(ares_core::GenerationMetadata::default());
}

#[test]
fn stock_tiq8_tall_box_fits_when_last_layer_is_below_the_height_limit() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = tiq8_project(
        &runner,
        TALL_BOX_TRANSFORM,
        Some(("printable_height", serde_json::json!("20.21"))),
    );
    NativeCase::slice_live(&runner, &project, "tiq8-tall-box-height-limit-")
        .compare(ares_core::GenerationMetadata::default());
}

#[test]
fn stock_tiq8_tall_box_with_unit_z_shrinkage_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = tiq8_project(
        &runner,
        TALL_BOX_TRANSFORM,
        Some((
            "filament_shrinkage_compensation_z",
            serde_json::json!(["100%"]),
        )),
    );
    NativeCase::slice_live(&runner, &project, "tiq8-tall-box-unit-z-")
        .compare(ares_core::GenerationMetadata::default());
}

fn tiq8_project(
    runner: &OrcaRunner,
    build_transform: &str,
    setting: Option<(&str, serde_json::Value)>,
) -> Vec<u8> {
    let repo = repo_root();
    let profiles = VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), "iQ").unwrap();
    let selected = crate::select_printer(&profiles, "iQ", "iQ TiQ8 0.4 Nozzle").unwrap();
    let exported = export(
        runner,
        &profiles,
        &selected,
        &repo.join("tests/parity/cube10.stl"),
    )
    .unwrap();
    place_cube(&exported.project, build_transform, setting)
}

fn slice_centered_tiq8(runner: &OrcaRunner, prefix: &str) -> (NativeCase, String) {
    let project = tiq8_project(runner, CUBE_TRANSFORM, None);
    let native = NativeCase::slice_live(runner, &project, prefix);
    let output = native.root.join("ares");
    fs::create_dir(&output).unwrap();
    let cli = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&output)
        .args(["--slice", "0", "--outputdir"])
        .arg(&output)
        .arg(native.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(output.join("stdout"), &cli.stdout).unwrap();
    fs::write(output.join("stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "CLI at {output:?}: {}", cli.status);
    let actual = fs::read_to_string(output.join("plate_1.gcode")).unwrap();
    crate::golden::compare_ordered_bytes_generator_only(
        native.native.as_bytes(),
        actual.as_bytes(),
    )
    .unwrap_or_else(|error| panic!("complete output at {:?}: {error}", native.root));
    (native, actual)
}

fn skirt(gcode: &str) -> (&str, Vec<&str>) {
    let (prefix, rest) = gcode.split_once(";TYPE:Skirt\n").unwrap();
    let start = prefix
        .lines()
        .rev()
        .find(|line| line.starts_with("G1 X") && line.contains(" Y"))
        .unwrap();
    let moves = rest
        .lines()
        .take_while(|line| !line.starts_with(";TYPE:"))
        .filter(|line| {
            ["G1 ", "G2 ", "G3 "]
                .iter()
                .any(|command| line.starts_with(command))
                && line.contains(" X")
                && line.contains(" E")
        })
        .collect::<Vec<_>>();
    assert!(!moves.is_empty());
    (start, moves)
}

fn place_cube(
    project: &[u8],
    build_transform: &str,
    setting: Option<(&str, serde_json::Value)>,
) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(project)).unwrap();
    let mut centered = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        centered
            .start_file(member.name(), SimpleFileOptions::default())
            .unwrap();
        if member.name() == "3D/3dmodel.model" {
            let mut xml = String::new();
            member.read_to_string(&mut xml).unwrap();
            let (resources, build) = xml.split_once("<build").unwrap();
            // 2.5.5's exporter places the stock cube at its profile position;
            // replace that build-item transform with the test placement.
            let marker = "transform=\"";
            assert_eq!(build.matches(marker).count(), 1);
            let start = build.find(marker).unwrap();
            let value_start = start + marker.len();
            let value_end = value_start + build[value_start..].find('"').unwrap();
            let mut patched = build.to_owned();
            patched.replace_range(value_start..value_end, build_transform);
            centered.write_all(resources.as_bytes()).unwrap();
            centered.write_all(b"<build").unwrap();
            centered.write_all(patched.as_bytes()).unwrap();
        } else if member.name() == "Metadata/project_settings.config"
            && let Some((key, value)) = &setting
        {
            let mut config: serde_json::Value = serde_json::from_reader(member).unwrap();
            *config.get_mut(key).unwrap() = value.clone();
            serde_json::to_writer(&mut centered, &config).unwrap();
        } else {
            std::io::copy(&mut member, &mut centered).unwrap();
        }
    }
    centered.finish().unwrap().into_inner()
}
