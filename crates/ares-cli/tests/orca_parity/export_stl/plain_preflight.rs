use std::{fs, path::Path, process::Command};

use super::default_placement::{inventory, report};
use crate::runner::repo_root;

const FIXTURES: &[&str] = &[
    "bambu-boundary-absent.3mf",
    "bambu-boundary-empty.3mf",
    "bambu-boundary-nonempty.3mf",
    "bambu-malformed-project-config.3mf",
    "bambu-modern-absent.3mf",
    "bambu-modern-empty.3mf",
    "bambu-modern-nonempty.3mf",
    "bambu-modern-unknown-project-config.3mf",
    "malformed-project-config.3mf",
    "old-untagged-orca-absent.3mf",
    "old-untagged-orca-empty.3mf",
    "old-untagged-orca-nonempty.3mf",
    "other-empty.3mf",
    "other-nonempty.3mf",
    "other-unknown-project-config.3mf",
    "prusa-absent.3mf",
    "prusa-empty.3mf",
    "prusa-legacy-print-config.3mf",
    "prusa-model-config.3mf",
    "prusa-nonempty.3mf",
    "tagged-orca-absent.3mf",
    "tagged-orca-empty.3mf",
    "tagged-orca-nonempty.3mf",
    "tagged-orca-precedence-absent.3mf",
    "tagged-orca-precedence-empty.3mf",
    "tagged-orca-precedence-nonempty.3mf",
    "tagged-orca-unknown-project-config.3mf",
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
fn cli_export_stl_plain_3mf_all_single_object_routes_match_native() {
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
                (*plural, args, None),
            );
        }
    }
}

fn compare_route(
    native_bin: &Path,
    root: &Path,
    fixture: &Path,
    (plural, args, presets): (bool, &[&str], Option<(&str, &str)>),
) {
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
        if let Some((settings, filament)) = presets {
            command.args(["--load-settings", settings, "--load-filaments", filament]);
        }
        if plural {
            command.args(["--export-stls", "out/meshes"]);
        } else {
            command.arg("--export-stl");
        }
        let output = command.arg("../input.3mf").output().unwrap();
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
    for path in inventory(&native_cwd) {
        let expected = fs::read(native_cwd.join(&path)).unwrap();
        let actual = fs::read(ares_cwd.join(&path)).unwrap();
        if path == Path::new("out/result.json") {
            assert_eq!(report(&actual), report(&expected), "{label}: {path:?}");
        } else if path == Path::new("00000.log") {
            let normalize = |cwd: &Path, bytes: &[u8]| {
                normalize_log(
                    cwd,
                    std::str::from_utf8(bytes).expect("diagnostic log is UTF-8"),
                )
            };
            assert_eq!(
                normalize(&ares_cwd, &actual),
                normalize(&native_cwd, &expected),
                "{label}: {path:?}"
            );
            let native_log = normalize(&native_cwd, &expected);
            if label.contains("malformed-project-config") {
                assert_eq!(
                    native_log.lines().collect::<Vec<_>>(),
                    [
                        "load_from_json: parse <RUN-LOCAL>/orcaslicer_model/<RUN>/_temp_3.config got a nlohmann::detail::parse_error, reason = [json.exception.parse_error.101] parse error at line 1, column 2: syntax error while parsing object key - unexpected end of input; expected string literal",
                        "Error load config from json:JsonParseError: [json.exception.parse_error.101] parse error at line 1, column 2: syntax error while parsing object key - unexpected end of input; expected string literal",
                    ],
                    "{label}: log records"
                );
            }
        } else {
            assert_eq!(actual, expected, "{label}: {path:?}");
        }
    }
}

fn normalize_log(cwd: &Path, log: &str) -> String {
    let temp = cwd.join("tmp");
    let mut normalized = log.to_owned();
    if let Some((prefix, rest)) = normalized.split_once("load_from_json: parse ")
        && let Some((path, suffix)) = rest.split_once(" got a nlohmann::detail::parse_error")
    {
        let path = Path::new(path);
        let relative = path
            .strip_prefix(&temp)
            .expect("parse path is under the run-local TMPDIR");
        let components: Vec<_> = relative.components().collect();
        assert_eq!(components.len(), 5, "unexpected temp path shape: {path:?}");
        assert!(
            components[0]
                .as_os_str()
                .to_string_lossy()
                .starts_with("orcaslicer_")
        );
        assert_eq!(components[1].as_os_str(), "orcaslicer_model");
        assert_eq!(components[4].as_os_str(), "_temp_3.config");
        normalized = format!(
            "{prefix}load_from_json: parse <RUN-LOCAL>/orcaslicer_model/<RUN>/_temp_3.config got a nlohmann::detail::parse_error{suffix}"
        );
    }
    normalized
}

#[test]
fn cli_export_stl_bbl_plain_loaded_presets_matches_native() {
    let Some(runner) = crate::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixtures = repo_root().join("tests/parity/three-mf-geometry-import");
    let presets = repo_root().join("tests/parity/arachne");
    let settings = format!(
        "{};{}",
        presets.join("machine.json").display(),
        presets.join("process.json").display()
    );
    let filament = presets.join("filament.json").display().to_string();
    for fixture in [
        "bambu-boundary-absent.3mf",
        "tagged-orca-absent.3mf",
        "bambu-future-format.3mf",
        "bambu-versioned-components.3mf",
    ] {
        for (route, plural, args) in [
            ("graphics-plain", false, &[][..]),
            ("graphics-plural", true, &[][..]),
            ("graphics-arrange", false, &["--arrange", "1"][..]),
        ] {
            compare_route(
                runner.bin(),
                &runner.work_dir().join(format!("{fixture}-{route}")),
                &fixtures.join(fixture),
                (plural, args, Some((settings.as_str(), filament.as_str()))),
            );
        }
    }
}
