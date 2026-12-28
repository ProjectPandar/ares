use std::{ffi::OsString, fs, path::Path, process::Command};

use super::super::{super::cli_no_check::run, ARCHIVE, archive_members};
use crate::{
    golden::{GeneratorKind, normalize_one_generator_line},
    runner::{OrcaRunner, repo_root},
};

const MK4_MACHINE: &str = "OrcaSlicer/resources/profiles/Prusa/machine/Prusa MK4 0.4 nozzle.json";
const MK4_PROCESS: &str = "OrcaSlicer/resources/profiles/Prusa/process/0.20mm Standard @MK4.json";
const MK4_FILAMENT: &str =
    "OrcaSlicer/resources/profiles/Prusa/filament/Generic PLA @Prusa MK4.json";

#[test]
fn five_stls_arranged_overflow_two_plates_unsliced_3mf() {
    check("ovf2-arr1", 5, true, &["--arrange", "1"], 2);
}

#[test]
fn nine_stls_arranged_overflow_three_plates_unsliced_3mf() {
    check("ovf3-arr1", 9, true, &["--arrange", "1"], 3);
}

#[test]
fn five_stls_rotations_overflow_two_plates_unsliced_3mf() {
    check(
        "ovf2-rot1",
        5,
        true,
        &["--arrange", "1", "--allow-rotations=1"],
        2,
    );
}

#[test]
fn five_stls_default_arrange_overflow_two_plates_unsliced_3mf() {
    check("ovf2-default", 5, true, &[], 2);
}

#[test]
fn five_stls_without_presets_overflow_two_plates_unsliced_3mf() {
    check("ovf2-nopresets", 5, false, &["--arrange", "1"], 2);
}

pub(super) fn box_stl(sx: f32, sy: f32, sz: f32) -> Vec<u8> {
    let (hx, hy) = (sx * 0.5, sy * 0.5);
    let v = [
        [-hx, -hy, 0.0],
        [hx, -hy, 0.0],
        [hx, hy, 0.0],
        [-hx, hy, 0.0],
        [-hx, -hy, sz],
        [hx, -hy, sz],
        [hx, hy, sz],
        [-hx, hy, sz],
    ];
    let faces = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    let mut out = vec![0_u8; 80];
    out.extend((faces.len() as u32).to_le_bytes());
    for [a, b, c] in faces {
        let (p0, p1, p2) = (v[a], v[b], v[c]);
        let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let w = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let n = [
            u[1] * w[2] - u[2] * w[1],
            u[2] * w[0] - u[0] * w[2],
            u[0] * w[1] - u[1] * w[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let n = if len > 0.0 {
            [n[0] / len, n[1] / len, n[2] / len]
        } else {
            [0.0; 3]
        };
        for point in [n, p0, p1, p2] {
            for coord in point {
                out.extend(coord.to_le_bytes());
            }
        }
        out.extend([0_u8; 2]);
    }
    out
}

pub(super) fn mk4_preset_args() -> Vec<OsString> {
    let repo = repo_root();
    let machine = repo.join(MK4_MACHINE);
    let process = repo.join(MK4_PROCESS);
    let filament = repo.join(MK4_FILAMENT);
    vec![
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into_os_string(),
    ]
}

fn check(label: &str, count: usize, with_presets: bool, extra: &[&str], expected_plates: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner
        .work_dir()
        .join(format!("multi-stl-overflow-{label}"));
    fs::create_dir_all(&root).unwrap();
    let stl_path = root.join("box90.stl");
    fs::write(&stl_path, box_stl(90.0, 90.0, 10.0)).unwrap();

    let mut args = Vec::<OsString>::new();
    if with_presets {
        args.extend(mk4_preset_args());
    }
    args.extend(extra.iter().map(OsString::from));
    args.extend(["--export-3mf".into(), ARCHIVE.into()]);
    for _ in 0..count {
        args.push(stl_path.clone().into_os_string());
    }

    let native = run(runner.bin(), &root, "native", &args);
    let actual = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(actual.status.code(), Some(0), "{root:?}");

    let native_3mf = root.join("native/cwd").join(ARCHIVE);
    let actual_3mf = root.join("ares/cwd").join(ARCHIVE);
    let expected_members = archive_members(&native_3mf);
    let actual_members = archive_members(&actual_3mf);
    let member = |members: &[(String, Vec<u8>)], name: &str| {
        members
            .iter()
            .find(|(entry, _)| entry == name)
            .map(|(_, bytes)| std::str::from_utf8(bytes).unwrap().to_owned())
            .unwrap_or_else(|| panic!("missing {name} in {root:?}"))
    };
    let expected_ms = member(&expected_members, "Metadata/model_settings.config");
    let actual_ms = member(&actual_members, "Metadata/model_settings.config");
    assert_eq!(
        expected_ms.matches("<plate>").count(),
        expected_plates,
        "{root:?}"
    );
    let plates_tail = |xml: &str| xml[xml.find("<plate>").unwrap()..].to_owned();
    assert_eq!(
        plates_tail(&actual_ms),
        plates_tail(&expected_ms),
        "{root:?}"
    );

    if with_presets {
        verify_native_reslice(
            runner.bin(),
            &root,
            &native_3mf,
            &actual_3mf,
            expected_plates,
        );
    }
}

pub(super) fn verify_native_reslice(
    native_bin: &Path,
    root: &Path,
    native_3mf: &Path,
    actual_3mf: &Path,
    expected_plates: usize,
) {
    let reslice = |name: &str, path: &Path| {
        let dir = root.join(name);
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(native_bin)
                .current_dir(&dir)
                .args(["--arrange", "0", "--slice", "0", "--outputdir", "out"])
                .arg(path),
        );
        assert_eq!(output.status.code(), Some(0), "{dir:?}");
        out
    };
    let nat_out = reslice("reslice-native", native_3mf);
    let ares_out = reslice("reslice-ares", actual_3mf);
    for plate in 1..=expected_plates {
        let file = format!("plate_{plate}.gcode");
        let expected = fs::read(nat_out.join(&file)).unwrap();
        let actual = fs::read(ares_out.join(&file)).unwrap();
        assert_eq!(
            normalize_one_generator_line(&actual, GeneratorKind::Orca).unwrap(),
            normalize_one_generator_line(&expected, GeneratorKind::Orca).unwrap(),
            "{root:?} ({file})"
        );
    }
}
