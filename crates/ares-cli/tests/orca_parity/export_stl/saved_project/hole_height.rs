use std::{fs, path::Path, process::Command};

use super::{
    super::{compare, repair_route::soup_stl},
    inventory, report,
    unchanged::resave_stl,
};
use crate::{OrcaRunner, case_support::export_3mf::archive_members};

// Lower one roof corner close to the base without joining it to the base
// vertex. Both diagonals of the bent rim are available to the hole filler.
fn separated_roof() -> Vec<u8> {
    let vertices = [
        [-5., -5., 0.],
        [-5., 5., 0.],
        [5., 5., 0.],
        [5., -5., 0.],
        [-5., -5., 10.],
        [4.5, 4.5, 0.5],
        [-5., 5., 10.],
        [5., -5., 10.],
        [5., 5., 10.],
    ];
    let faces = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 5, 6],
        [4, 7, 5],
        [0, 3, 7],
        [0, 7, 4],
        [1, 6, 8],
        [1, 8, 2],
        [0, 4, 6],
        [0, 6, 1],
        [3, 2, 8],
        [3, 8, 7],
    ];
    soup_stl(&vertices, &faces)
}

fn compare_roof(args: &[&str], payload: &str, repair: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("roof.stl");
    fs::write(&source, separated_roof()).unwrap();
    resave_stl(&runner, &source);

    let export = |side: &str, mut command: Command| {
        let dir = root.join(side);
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::create_dir(dir.join("tmp")).unwrap();
        command.current_dir(&dir).env("TMPDIR", dir.join("tmp"));
        if repair {
            command.arg("--repair");
        }
        let output = command
            .args(args)
            .args(["--outputdir", "out", "../saved.3mf"])
            .output()
            .unwrap();
        fs::write(dir.with_extension("stdout"), output.stdout).unwrap();
        fs::write(dir.with_extension("stderr"), &output.stderr).unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{side}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stderr.is_empty(),
            "{side}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let mut files = vec![Path::new(payload).to_owned()];
        if cfg!(target_os = "linux") {
            files.push("out/result.json".into());
        }
        files.sort();
        assert_eq!(inventory(&dir), files, "{side} files");
        dir
    };
    let mut native = Command::new(runner.bin());
    native.arg("--logfile").arg(root.join("native.log"));
    let expected = export("native", native);
    let actual = export("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
    if cfg!(target_os = "linux") {
        let read = |dir: &Path| report(&fs::read(dir.join("out/result.json")).unwrap());
        assert_eq!(read(&actual), read(&expected));
    }
    let contents = |dir: &Path| {
        let path = dir.join(payload);
        if payload.ends_with(".3mf") {
            archive_members(&path)
        } else {
            vec![(payload.to_owned(), fs::read(path).unwrap())]
        }
    };
    compare(&contents(&expected), &contents(&actual));
}

#[test]
fn repair_uses_hole_height_for_bent_roof_in_3mf() {
    compare_roof(&["--export-3mf", "model.3mf"], "out/model.3mf", true);
}

#[test]
fn repair_uses_hole_height_for_bent_roof_in_stl() {
    compare_roof(&["--export-stl"], "out/stl/obj_1_roof.stl", true);
}

#[test]
fn repair_uses_hole_height_for_bent_roof_in_stls() {
    compare_roof(
        &["--export-stls", "plurals"],
        "plurals/obj_1_roof.stl",
        true,
    );
}

#[test]
fn export_3mf_keeps_the_bent_roof_open_without_repair() {
    compare_roof(&["--export-3mf", "model.3mf"], "out/model.3mf", false);
}

#[test]
fn export_stl_keeps_the_bent_roof_open_without_repair() {
    compare_roof(&["--export-stl"], "out/stl/obj_1_roof.stl", false);
}

#[test]
fn export_stls_keeps_the_bent_roof_open_without_repair() {
    compare_roof(
        &["--export-stls", "plurals"],
        "plurals/obj_1_roof.stl",
        false,
    );
}
