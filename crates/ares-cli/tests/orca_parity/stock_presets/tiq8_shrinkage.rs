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
    let repo = repo_root();
    let profiles = VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), "iQ").unwrap();
    let selected = crate::select_printer(&profiles, "iQ", "iQ TiQ8 0.4 Nozzle").unwrap();
    let exported = export(
        &runner,
        &profiles,
        &selected,
        &repo.join("tests/parity/cube10.stl"),
    )
    .unwrap();
    let project = center_cube(&exported.project);
    let native = NativeCase::slice_live(&runner, &project, "tiq8-skirt-");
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
    let (native_start, native_moves) = skirt(&native.native);
    let (ares_start, ares_moves) = skirt(&actual);
    assert_eq!(ares_start, native_start, "skirt travel at {output:?}");
    assert_eq!(ares_moves.len(), native_moves.len(), "{output:?}");
    for (actual, expected) in ares_moves.into_iter().zip(native_moves) {
        assert_eq!(actual, expected, "skirt extrusion at {output:?}");
    }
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

fn center_cube(project: &[u8]) -> Vec<u8> {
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
            let transform = "transform=\"1 0 0 0 1 0 0 0 1 0 0 5\"";
            assert_eq!(build.matches(transform).count(), 1);
            centered.write_all(resources.as_bytes()).unwrap();
            centered.write_all(b"<build").unwrap();
            centered
                .write_all(
                    build
                        .replace(transform, "transform=\"1 0 0 0 1 0 0 0 1 250 200 5\"")
                        .as_bytes(),
                )
                .unwrap();
        } else {
            std::io::copy(&mut member, &mut centered).unwrap();
        }
    }
    centered.finish().unwrap().into_inner()
}
