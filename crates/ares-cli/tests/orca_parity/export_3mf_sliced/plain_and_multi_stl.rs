use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::super::super::direct_stl_slice::{inventory, normalized_gcode, normalized_report};
use super::super::{GCODE, OrcaRunner, compare_sliced_archives, invoke, read_members};
use crate::{native_wall_clock::result_comparison_bytes, runner::repo_root};

const ARCHIVE: &str = "out.3mf";
const LOOSE_GCODE: &str = "plate_1.gcode";

fn preset_args() -> Vec<String> {
    let dir = repo_root().join("tests/parity/cli-explicit-machine-limits");
    vec![
        "--load-settings".into(),
        format!(
            "{};{}",
            dir.join("machine.json").display(),
            dir.join("process.json").display()
        ),
        "--load-filaments".into(),
        dir.join("filament.json").display().to_string(),
    ]
}

fn copy_fixture(dir: &Path, rel: &str, name: &str) {
    fs::copy(repo_root().join(rel), dir.join(name)).unwrap();
}

fn shifted_cube_stl(dx: f32, dy: f32) -> Vec<u8> {
    let mut data = fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    let triangles = u32::from_le_bytes(data[80..84].try_into().unwrap()) as usize;
    for triangle in 0..triangles {
        let base = 84 + triangle * 50;
        for vertex in 0..3 {
            let offset = base + 12 + vertex * 12;
            let x = f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()) + dx;
            let y = f32::from_le_bytes(data[offset + 4..offset + 8].try_into().unwrap()) + dy;
            data[offset..offset + 4].copy_from_slice(&x.to_le_bytes());
            data[offset + 4..offset + 8].copy_from_slice(&y.to_le_bytes());
        }
    }
    data
}

fn run_success(
    setup: impl Fn(&Path),
    extra_args: &[&str],
    inputs: &[&str],
    outputdir: bool,
    selector: u32,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir.join("out")).unwrap();
        setup(dir);
    }
    let mut owned = preset_args();
    owned.extend(extra_args.iter().map(|arg| (*arg).to_owned()));
    if outputdir {
        owned.extend(["--outputdir".into(), "out".into()]);
    }
    owned.extend(["--export-3mf".into(), ARCHIVE.into()]);
    owned.extend(inputs.iter().map(|input| (*input).to_owned()));
    let argv: Vec<&str> = owned.iter().map(String::as_str).collect();
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(0),
        "Native failed at {}",
        root.display()
    );
    assert_eq!(
        invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv),
        Some(0),
        "Ares failed at {}",
        root.display()
    );
    let native_out = if outputdir {
        native.join("out")
    } else {
        native.clone()
    };
    let ares_out = if outputdir {
        ares.join("out")
    } else {
        ares.clone()
    };
    if outputdir {
        for out in [&native_out, &ares_out] {
            assert_eq!(
                inventory(out),
                [ARCHIVE, LOOSE_GCODE, "result.json"],
                "{}",
                root.display()
            );
            let loose = fs::read(out.join(LOOSE_GCODE)).unwrap();
            let members = read_members(&out.join(ARCHIVE));
            let embedded = members.iter().find(|member| member.name == GCODE).unwrap();
            assert!(embedded.bytes == loose, "archive G-code differs at {out:?}");
        }
        assert!(
            normalized_gcode(&native_out.join(LOOSE_GCODE))
                == normalized_gcode(&ares_out.join(LOOSE_GCODE)),
            "loose G-code differs at {}",
            root.display()
        );
    } else {
        for dir in [&native, &ares] {
            assert!(dir.join(ARCHIVE).exists());
            assert!(dir.join("result.json").exists());
            assert!(!dir.join(LOOSE_GCODE).exists());
            assert!(inventory(&dir.join("out")).is_empty());
        }
    }
    let report = normalized_report(&native_out);
    assert_eq!(report["return_code"], 0);
    assert_eq!(report["plate_index"], selector);
    assert_eq!(normalized_report(&ares_out), report, "{}", root.display());
    compare_sliced_archives(&native_out.join(ARCHIVE), &ares_out.join(ARCHIVE));
}

fn run_failure(
    setup: impl Fn(&Path),
    use_presets: bool,
    extra_args: &[&str],
    inputs: &[&str],
    expected_exit: i32,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir.join("out")).unwrap();
        setup(dir);
    }
    let mut owned = if use_presets {
        preset_args()
    } else {
        Vec::new()
    };
    owned.extend(extra_args.iter().map(|arg| (*arg).to_owned()));
    owned.extend([
        "--outputdir".into(),
        "out".into(),
        "--export-3mf".into(),
        ARCHIVE.into(),
    ]);
    owned.extend(inputs.iter().map(|input| (*input).to_owned()));
    let argv: Vec<&str> = owned.iter().map(String::as_str).collect();
    let native_exit = invoke(runner.bin(), &native, &argv);
    assert_eq!(
        native_exit,
        Some(expected_exit),
        "Native exit differs at {}",
        root.display()
    );
    let ares_exit = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv);
    assert_eq!(
        ares_exit,
        native_exit,
        "Ares exit differs at {}",
        root.display()
    );
    assert_eq!(
        inventory(&native.join("out")),
        ["result.json"],
        "{}",
        root.display()
    );
    assert_eq!(
        inventory(&ares.join("out")),
        ["result.json"],
        "{}",
        root.display()
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(native.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares.join("out/result.json")).unwrap()),
        "failure report differs at {}",
        root.display()
    );
}

fn root_model_with_settings_3mf() -> Vec<u8> {
    let bytes = fs::read(repo_root().join("tests/parity/convert-unit-inputs/tiny.3mf")).unwrap();
    let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut body = Vec::new();
        entry.read_to_end(&mut body).unwrap();
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(&body).unwrap();
    }
    out.start_file(
        "Metadata/model_settings.config",
        SimpleFileOptions::default(),
    )
    .unwrap();
    out.write_all(
        br#"<config><object id="1"><metadata key="name" value="tiny"/></object></config>"#,
    )
    .unwrap();
    out.finish().unwrap().into_inner()
}

#[test]
fn bbl_plain_3mf_with_model_settings_slice_zero_matches_native() {
    run_success(
        |dir| {
            fs::write(dir.join("tiny.3mf"), root_model_with_settings_3mf()).unwrap();
        },
        &["--slice", "0"],
        &["tiny.3mf"],
        true,
        0,
    );
}

#[test]
fn bbl_plain_3mf_slice_zero_auto_matches_native() {
    run_success(
        |dir| copy_fixture(dir, "tests/parity/convert-unit-inputs/tiny.3mf", "tiny.3mf"),
        &["--slice", "0"],
        &["tiny.3mf"],
        true,
        0,
    );
}

#[test]
fn bbl_plain_3mf_slice_zero_arrange_disabled_matches_native() {
    run_success(
        |dir| copy_fixture(dir, "tests/parity/convert-unit-inputs/tiny.3mf", "tiny.3mf"),
        &["--arrange", "0", "--slice", "0"],
        &["tiny.3mf"],
        true,
        0,
    );
}

#[test]
fn bbl_plain_3mf_slice_zero_arrange_forced_matches_native() {
    run_success(
        |dir| copy_fixture(dir, "tests/parity/convert-unit-inputs/tiny.3mf", "tiny.3mf"),
        &["--arrange", "1", "--slice", "0"],
        &["tiny.3mf"],
        true,
        0,
    );
}

#[test]
fn bbl_plain_3mf_slice_one_auto_matches_native() {
    run_success(
        |dir| copy_fixture(dir, "tests/parity/convert-unit-inputs/tiny.3mf", "tiny.3mf"),
        &["--slice", "1"],
        &["tiny.3mf"],
        true,
        1,
    );
}

#[test]
fn bbl_plain_3mf_slice_zero_without_presets_matches_native() {
    run_failure(
        |dir| copy_fixture(dir, "tests/parity/convert-unit-inputs/tiny.3mf", "tiny.3mf"),
        false,
        &["--slice", "0"],
        &["tiny.3mf"],
        205,
    );
}

#[test]
fn multi_object_plain_3mf_slice_zero_preserves_source_object_ids() {
    run_success(
        |dir| {
            copy_fixture(
                dir,
                "tests/parity/export-stl-plain-raw/multi.3mf",
                "multi.3mf",
            );
        },
        &["--slice", "0"],
        &["multi.3mf"],
        true,
        0,
    );
}

#[test]
fn multi_stl_slice_zero_auto_arrange_outputdir_matches_native() {
    run_success(
        |dir| {
            copy_fixture(dir, "tests/parity/cube10.stl", "cube10.stl");
            copy_fixture(dir, "tests/parity/cube10.stl", "cube10b.stl");
        },
        &["--slice", "0"],
        &["cube10.stl", "cube10b.stl"],
        true,
        0,
    );
}

#[test]
fn multi_stl_slice_zero_auto_arrange_without_outputdir_matches_native() {
    run_success(
        |dir| {
            copy_fixture(dir, "tests/parity/cube10.stl", "cube10.stl");
            copy_fixture(dir, "tests/parity/cube10.stl", "cube10b.stl");
        },
        &["--slice", "0"],
        &["cube10.stl", "cube10b.stl"],
        false,
        0,
    );
}

#[test]
fn multi_stl_slice_zero_arrange_disabled_on_bed_matches_native() {
    let a = shifted_cube_stl(60.0, 60.0);
    let b = shifted_cube_stl(100.0, 60.0);
    run_success(
        |dir| {
            fs::write(dir.join("a.stl"), &a).unwrap();
            fs::write(dir.join("b.stl"), &b).unwrap();
        },
        &["--arrange", "0", "--slice", "0"],
        &["a.stl", "b.stl"],
        true,
        0,
    );
}

#[test]
fn multi_stl_slice_one_arrange_disabled_on_bed_matches_native() {
    let a = shifted_cube_stl(60.0, 60.0);
    let b = shifted_cube_stl(100.0, 60.0);
    run_success(
        |dir| {
            fs::write(dir.join("a.stl"), &a).unwrap();
            fs::write(dir.join("b.stl"), &b).unwrap();
        },
        &["--arrange", "0", "--slice", "1"],
        &["a.stl", "b.stl"],
        true,
        1,
    );
}

#[test]
fn multi_stl_slice_zero_arrange_disabled_outside_bed_matches_native() {
    run_failure(
        |dir| {
            copy_fixture(dir, "tests/parity/cube10.stl", "cube10.stl");
            copy_fixture(dir, "tests/parity/cube10.stl", "cube10b.stl");
        },
        true,
        &["--arrange", "0", "--slice", "0"],
        &["cube10.stl", "cube10b.stl"],
        206,
    );
}
