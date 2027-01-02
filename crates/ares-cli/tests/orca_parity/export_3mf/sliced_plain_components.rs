use std::{ffi::OsString, fs, path::Path, process::Command};

use super::super::{OrcaRunner, archive_members};
use crate::runner::repo_root;

const FIXTURES: [&str; 4] = [
    "other-components-instances.3mf",
    "prusa-components-instances.3mf",
    "prusa-future-format.3mf",
    "prusa-versioned-components.3mf",
];

fn member_differences(
    (native, ares): (&Path, &Path),
    (fixture, variant): (&str, &str),
) -> Vec<String> {
    ["3D/3dmodel.model", "Metadata/plate_1.json"]
        .into_iter()
        .filter(|name| member(native, name) != member(ares, name))
        .map(|name| format!("{fixture} {variant} {name} differs"))
        .collect()
}

fn member(path: &Path, name: &str) -> Vec<u8> {
    archive_members(path)
        .into_iter()
        .find(|(member, _)| member == name)
        .map(|(_, bytes)| bytes)
        .unwrap()
}

fn invoke(bin: &Path, dir: &Path, fixture: &str, flags: &[&str]) -> std::process::Output {
    let output = dir.join("export.3mf");
    let _ = fs::remove_file(&output);
    let presets = repo_root().join("tests/parity/bbl-explicit-settings");
    let settings = format!(
        "{};{}",
        presets.join("machine.json").display(),
        presets.join("process.json").display()
    );
    let appdir = crate::orca_job_appdir::job_appdir(dir.join("app"));
    let tmp = dir.join("tmp");
    fs::create_dir_all(&appdir).unwrap();
    fs::create_dir_all(&tmp).unwrap();
    let filament = presets.join("pla.json").display().to_string();
    let output_name = output.to_str().unwrap().to_owned();
    let mut args: Vec<OsString> = vec![
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        filament.into(),
        "--slice".into(),
        "0".into(),
        "--export-3mf".into(),
        output_name.into(),
    ];
    args.extend(flags.iter().map(OsString::from));
    args.push(fixture.into());
    Command::new(bin)
        .current_dir(dir)
        .env("TMPDIR", &tmp)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(&args)
        .output()
        .unwrap()
}

#[test]
fn sliced_plain_components_preserve_shared_mesh_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("sliced-plain-components");
    let mut failures = Vec::new();
    for fixture in FIXTURES {
        for (variant, flags) in [
            ("plain", &[][..]),
            ("ensure-on-bed", &["--ensure-on-bed"][..]),
            ("arrange", &["--arrange", "1"][..]),
        ] {
            let case = root.join(format!("{fixture}-{variant}"));
            let native_dir = case.join("native");
            let ares_dir = case.join("ares");
            for side in [&native_dir, &ares_dir] {
                fs::create_dir_all(side).unwrap();
                fs::copy(
                    repo_root()
                        .join("tests/parity/three-mf-geometry-import")
                        .join(fixture),
                    side.join(fixture),
                )
                .unwrap();
            }
            let native = invoke(runner.bin(), &native_dir, fixture, flags);
            if !native.status.success() {
                failures.push(format!(
                    "{fixture} {variant} Native: {}",
                    String::from_utf8_lossy(&native.stderr)
                ));
                continue;
            }
            let ares = invoke(
                Path::new(env!("CARGO_BIN_EXE_ares")),
                &ares_dir,
                fixture,
                flags,
            );
            if !ares.status.success() {
                failures.push(format!(
                    "{fixture} {variant} Ares: {}",
                    String::from_utf8_lossy(&ares.stderr)
                ));
                continue;
            }
            failures.extend(member_differences(
                (&native_dir.join("export.3mf"), &ares_dir.join("export.3mf")),
                (fixture, variant),
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
