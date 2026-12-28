use std::{fs, path::Path, process::Command};

use super::default_placement::{inventory, report};
use crate::runner::repo_root;

const FIXTURES: &[&str] = &[
    "bambu-future-format.3mf",
    "bambu-versioned-components.3mf",
    "other-components-instances.3mf",
    "prusa-components-instances.3mf",
    "prusa-future-format.3mf",
    "prusa-versioned-components.3mf",
];

const ROUTES: &[(&str, bool, &[&str])] = &[
    ("plain", false, &[]),
    ("arrange", false, &["--arrange", "1"]),
    ("orient", false, &["--orient", "1"]),
    ("repair", false, &["--repair"]),
    ("plural-plain", true, &[]),
    ("plural-arrange", true, &["--arrange", "1"]),
    ("plural-orient", true, &["--orient", "1"]),
    ("plural-repair", true, &["--repair"]),
];

#[test]
fn cli_export_stl_plain_3mf_component_instances_all_routes_match_native() {
    let Some(runner) = crate::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixtures = repo_root().join("tests/parity/three-mf-geometry-import");
    for fixture in FIXTURES {
        for (route, plural, args) in ROUTES {
            compare_route(
                runner.bin(),
                &runner.work_dir().join(format!("{fixture}-{route}")),
                &fixtures.join(fixture),
                *plural,
                args,
            );
        }
    }
}

fn compare_route(native_bin: &Path, root: &Path, fixture: &Path, plural: bool, args: &[&str]) {
    let label = root.file_name().unwrap().to_string_lossy();
    fs::create_dir_all(root).unwrap();
    fs::copy(fixture, root.join("input.3mf")).unwrap();
    let run = |side: &str, bin: &Path| {
        let cwd = root.join(side);
        fs::create_dir_all(&cwd).unwrap();
        let temp = cwd.join("tmp");
        fs::create_dir_all(&temp).unwrap();
        let mut command = Command::new(bin);
        command
            .current_dir(&cwd)
            .env("TMPDIR", &temp)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--outputdir", "out"])
            .args(args);
        if plural {
            command.args(["--export-stls", "out/meshes"]);
        } else {
            command.arg("--export-stl");
        }
        let output = crate::runner::native_command::output(command.arg("../input.3mf"));
        (cwd, output)
    };
    let (native_cwd, native) = run("native", native_bin);
    let (ares_cwd, ares) = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));

    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label}: exit; Native stderr {:?}; Ares stderr {:?}",
        String::from_utf8_lossy(&native.stderr),
        String::from_utf8_lossy(&ares.stderr),
    );
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
    assert_eq!(
        inventory(&ares_cwd),
        inventory(&native_cwd),
        "{label}: inventory"
    );
    let native_expected = if label.starts_with("bambu-") {
        None
    } else {
        Some(format!(
            "its_write_stl_binary: Couldn't open {}/obj_3_<RUN>/input.3mf.stl for writing",
            if plural { "out/meshes" } else { "out/stl" }
        ))
    };
    for path in inventory(&native_cwd) {
        let expected = fs::read(native_cwd.join(&path)).unwrap();
        let actual = fs::read(ares_cwd.join(&path)).unwrap();
        if path == Path::new("out/result.json") {
            assert_eq!(report(&actual), report(&expected), "{label}: {path:?}");
        } else if path == Path::new("00000.log") {
            let normalize = |cwd: &Path, bytes: &[u8]| {
                normalize_log(
                    root,
                    cwd,
                    std::str::from_utf8(bytes).expect("diagnostic log is UTF-8"),
                )
            };
            let ares_log = normalize(&ares_cwd, &actual);
            let native_log = normalize(&native_cwd, &expected);
            assert_eq!(ares_log, native_log, "{label}: {path:?}");
            assert_eq!(
                native_log.lines().collect::<Vec<_>>(),
                [native_expected.as_deref().unwrap_or_else(|| {
                    panic!("{label}: BBL-family route must not write a diagnostic log")
                })],
                "{label}: log records"
            );
        } else {
            assert_eq!(actual, expected, "{label}: {path:?}");
        }
    }
    if native_expected.is_none() {
        assert!(
            !native_cwd.join("00000.log").exists(),
            "{label}: log absent"
        );
    }
}

fn normalize_log(root: &Path, cwd: &Path, log: &str) -> String {
    let root = root.to_string_lossy();
    let cwd = cwd.to_string_lossy();
    log.replace(cwd.as_ref(), "<CWD>")
        .replace(root.as_ref(), "<RUN>")
}
