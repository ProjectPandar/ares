#![cfg(target_os = "linux")]
//! `arrange-hull` empty-layer routes, message streams, and the two-copy
//! sequential clearance hull (`OrcaSlicer.cpp:6562-7120`, `Print.cpp:896-1016`).

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use serde_json::Value;

use crate::{
    artifacts,
    case_support::cli_inventory,
    native_wall_clock::result_comparison_bytes,
    orca_job_appdir::job_appdir,
    runner::{OrcaRunner, repo_root},
};

const FILES: [&str; 3] = [
    "arrange-hull/duplicate-original.3mf",
    "arrange-hull/mirror-minimal.3mf",
    "arrange-hull/duplicate-minimal.3mf",
];
const ROUTES: [(&str, &[&str]); 4] = [
    ("slice-all", &["--slice", "0"]),
    ("slice-plate-1", &["--slice", "1"]),
    ("arrange-all", &["--arrange", "1", "--slice", "0"]),
    (
        "repetitions-arrange-all",
        &["--repetitions", "2", "--arrange", "1", "--slice", "0"],
    ),
];

#[test]
fn arrange_hull_empty_layer_routes_match_native_streams() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for file in FILES {
        let input = fs::read(repo_root().join("tests/parity").join(file)).unwrap();
        for (label, route) in ROUTES {
            compare_case(&runner, file, label, route, &input);
        }
    }
}

#[test]
fn arrange_hull_two_copy_by_object_uses_3d_hull() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source = repo_root().join("tests/parity/arrange-hull/mirror-minimal.3mf");
    let input = two_copy_by_object(&fs::read(source).unwrap());
    for (label, route) in ROUTES {
        let (native, ares, root) = run_pair(&runner, label, route, &input);
        if label == "arrange-all" {
            assert_eq!(native.status.code(), Some(156), "{label}");
        }
        assert!(
            ares.status.code() == native.status.code(),
            "{label}: exits {:?}/{:?}",
            native.status.code(),
            ares.status.code()
        );
        assert_eq!(ares.stdout, native.stdout, "{label}");
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir(&root).join("out/result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir(&root).join("out/result.json")).unwrap()),
            "{label}"
        );
        assert_eq!(
            fs::read(ares_dir(&root).join("slice.log")).unwrap(),
            fs::read(native_dir(&root).join("slice.log")).unwrap(),
            "{label}"
        );
        assert_stderr(&native.stderr, &ares.stderr, label);
    }
}

#[test]
fn arrange_hull_bare_gui_routes_match_native_message() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for file in FILES {
        let input = fs::read(repo_root().join("tests/parity").join(file)).unwrap();
        for route in [["--arrange", "1"], ["--repetitions", "2"]] {
            check_bare_gui_route(&runner, file, &route, &input);
        }
    }
}

#[test]
fn arrange_hull_empty_outline_repetitions_slice_matches_native_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for file in [
        "arrange-hull/duplicate-minimal.3mf",
        "planar-cut/split-flat-two-sheets.3mf",
    ] {
        let input = fs::read(repo_root().join("tests/parity").join(file)).unwrap();
        compare_case(
            &runner,
            file,
            "repetitions2-slice1",
            &["--repetitions", "2", "--slice", "1"],
            &input,
        );
    }
}

fn check_bare_gui_route(runner: &OrcaRunner, file: &str, route: &[&str], input: &[u8]) {
    let (native, ares, _) = run_pair(runner, "bare-gui", route, input);
    assert_eq!(native.status.code(), Some(1), "{file} {route:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{file} {route:?}");
    assert_eq!(
        native.stderr, b"Neither DISPLAY nor a Wayland socket found, GUI mode not available.\n\n",
        "{file} {route:?}"
    );
    assert_eq!(ares.stderr, native.stderr, "{file} {route:?}");
}

#[test]
fn sequential_clearance_uses_rebuilt_centred_hull_frame() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input =
        fs::read(repo_root().join("tests/parity/sequential-clearance-skewed/witness.3mf")).unwrap();
    let (native, ares, root) = run_pair(
        &runner,
        "sequential-clearance-skewed",
        &["--slice", "0"],
        &input,
    );
    assert_eq!(
        native.status.code(),
        Some(0),
        "native stderr: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares stderr: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir(&root).join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir(&root).join("out/result.json")).unwrap())
    );
    assert_eq!(
        cli_inventory(&ares_dir(&root)),
        cli_inventory(&native_dir(&root))
    );
}

fn compare_case(runner: &OrcaRunner, file: &str, label: &str, route: &[&str], input: &[u8]) {
    let (native, ares, root) = run_pair(runner, label, route, input);
    assert_eq!(ares.status.code(), native.status.code(), "{file} {label}");
    assert_eq!(ares.stdout, native.stdout, "{file} {label}");
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir(&root).join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir(&root).join("out/result.json")).unwrap()),
        "{file} {label}"
    );
    assert_eq!(
        fs::read(ares_dir(&root).join("slice.log")).unwrap(),
        fs::read(native_dir(&root).join("slice.log")).unwrap(),
        "{file} {label}"
    );
    assert_stderr(&native.stderr, &ares.stderr, &format!("{file} {label}"));
    assert_eq!(
        cli_inventory(&ares_dir(&root)),
        cli_inventory(&native_dir(&root)),
        "{file} {label}"
    );
}

fn run_pair(
    runner: &OrcaRunner,
    label: &str,
    route: &[&str],
    input: &[u8],
) -> (
    std::process::Output,
    std::process::Output,
    std::path::PathBuf,
) {
    let root = tempfile::Builder::new()
        .prefix(&format!("arrange-hull-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    for side in ["native", "ares"] {
        let cwd = root.join(side).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
    }
    let args: Vec<String> = route
        .iter()
        .map(|arg| (*arg).to_owned())
        .chain(["--outputdir", "out", "input.3mf"].map(str::to_owned))
        .collect();
    let native = run_bin(runner.bin(), &root, "native", &args);
    let ares = run_bin(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    (native, ares, root)
}

fn run_bin(bin: &Path, root: &Path, side: &str, args: &[String]) -> std::process::Output {
    let cwd = root.join(side).join("cwd");
    let appdir = job_appdir(root.join(side).join("app"));
    let mut command = Command::new(bin);
    command
        .current_dir(&cwd)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--logfile", "slice.log"]);
    command.args(args);
    command.output().unwrap()
}

fn assert_stderr(native: &[u8], ares: &[u8], label: &str) {
    if ares.is_empty() {
        let prefix = std::str::from_utf8(native).unwrap();
        assert!(
            prefix.is_empty() || prefix.starts_with("\nQhull messages at ~Qhull()"),
            "{label}: unexpected native stderr {prefix:?}"
        );
        return;
    }
    let prefix = native.strip_suffix(ares).unwrap_or_else(|| {
        panic!(
            "{label}: native stderr does not end with Ares stderr\nnative={:?}\nares={:?}",
            String::from_utf8_lossy(native),
            String::from_utf8_lossy(ares)
        )
    });
    let prefix = std::str::from_utf8(prefix).unwrap();
    assert!(
        prefix.is_empty() || prefix.starts_with("\nQhull messages at ~Qhull()"),
        "{label}: unexpected stderr prefix {prefix:?}"
    );
}

fn ares_dir(root: &Path) -> std::path::PathBuf {
    root.join("ares/cwd")
}

fn native_dir(root: &Path) -> std::path::PathBuf {
    root.join("native/cwd")
}

fn two_copy_by_object(source: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let name = entry.name().to_owned();
        bytes = match name.as_str() {
            "3D/3dmodel.model" => duplicate_build_item(&bytes),
            "Metadata/model_settings.config" => duplicate_plate_instance(&bytes),
            "Metadata/project_settings.config" => with_by_object(&bytes),
            _ => bytes,
        };
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn duplicate_build_item(model: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(model).unwrap();
    let item = text
        .split_once("<item objectid=\"2\"")
        .and_then(|(_, rest)| rest.split_once("/>"))
        .map(|(body, _)| format!("<item objectid=\"2\"{body}/>"))
        .unwrap();
    let second = item.replace("00000002-b1ec", "00000003-b1ec").replace(
        "transform=\"1 0 0 0 1 0 0 0 1 205 205 0\"",
        "transform=\"1 0 0 0 1 0 0 0 1 225 205 0\"",
    );
    text.replace(&item, &format!("{item}\n  {second}"))
        .into_bytes()
}

fn duplicate_plate_instance(settings: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(settings).unwrap();
    let marker = "    <model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>";
    let start = text.find(marker).unwrap();
    let end = start + text[start..].find("</model_instance>").unwrap() + "</model_instance>".len();
    let instance = &text[start..end];
    let second = instance
        .replace("value=\"0\"", "value=\"1\"")
        .replace("value=\"14\"", "value=\"15\"");
    text.replace(instance, &format!("{instance}\n{second}"))
        .into_bytes()
}

fn with_by_object(settings: &[u8]) -> Vec<u8> {
    let mut value: Value = serde_json::from_slice(settings).unwrap();
    value["print_sequence"] = Value::String("by object".to_owned());
    serde_json::to_vec(&value).unwrap()
}
