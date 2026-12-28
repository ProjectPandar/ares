use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::route_harness::{
    assert_equal_outputs, normalize_result_json, parity_fixture, preset_paths, run_ares, run_native,
};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    runner::OrcaRunner,
};

fn pair_dirs(name: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("json-stream-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn write_pair(n: &Path, a: &Path, name: &str, bytes: &[u8]) {
    fs::write(n.join(name), bytes).unwrap();
    fs::write(a.join(name), bytes).unwrap();
}

#[test]
fn custom_gcode_json_diagnostics_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = parity_fixture("cube10.stl");
    let cases: &[(&str, &[u8])] = &[
        (
            "missing-color",
            br#"{"mode":"SingleExtruder","gcodes":[{"type":"Custom","print_z":0.4,"extruder":1}]}"#,
        ),
        (
            "wrong-type-color",
            br#"{"mode":"SingleExtruder","gcodes":[{"type":"Custom","print_z":0.4,"color":123,"extruder":1}]}"#,
        ),
        (
            "trailing-comma",
            br##"{"mode":"SingleExtruder","gcodes":[{"type":"Custom","print_z":0.4,"color":"#fff","extruder":1,}]}"##,
        ),
        (
            "utf16-bom",
            b"\xff\xfe\x7b\x00\x22\x00\x6d\x00\x6f\x00\x64\x00\x65\x00\x22\x00\x3a\x00\x22\x00\x53\x00\x69\x00\x6e\x00\x67\x00\x6c\x00\x65\x00\x45\x00\x78\x00\x74\x00\x72\x00\x75\x00\x64\x00\x65\x00\x72\x00\x22\x00\x7d\x00",
        ),
        (
            "comment",
            b"// comment\n{\"mode\":\"SingleExtruder\",\"gcodes\":[]}",
        ),
    ];
    for (name, bytes) in cases {
        let label = format!("custom-json-{name}");
        let (_tmp, n, a) = pair_dirs(name);
        write_pair(&n, &a, "g.json", bytes);
        let args = [
            "--debug",
            "0",
            "--slice",
            "1",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "--load-custom-gcodes",
            "g.json",
        ];
        let mut argv: Vec<&str> = args.to_vec();
        let cube_text = cube.to_string_lossy();
        argv.push(cube_text.as_ref());
        let native = run_native(&runner, &n, &argv);
        let ares = run_ares(&a, None, &argv);
        assert_eq!(native.code, Some(251), "{label}: native code");
        assert_eq!(ares.code, native.code, "{label}: exit code");
        assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
        assert_eq!(
            normalize_result_json(&ares.files["result.json"]),
            normalize_result_json(&native.files["result.json"]),
            "{label}: result.json"
        );
    }
}

#[test]
fn custom_gcode_json_stream_accepts_bom_and_trailing_text() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = parity_fixture("cube10.stl");
    let (_tmp, n, a) = pair_dirs("custom-success");
    let payload = b"\xef\xbb\xbf{\"mode\":\"SingleExtruder\",\"gcodes\":[{\"type\":\"Custom\",\"print_z\":0.4,\"color\":\"#fff\",\"extruder\":1,\"extra\":\"M117 stream\"}]}\n trailing text";
    write_pair(&n, &a, "g.json", payload);
    let cube_text = cube.to_string_lossy();
    let argv = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--load-custom-gcodes",
        "g.json",
        cube_text.as_ref(),
    ];
    let native = run_native(&runner, &n, &argv);
    let ares = run_ares(&a, None, &argv);
    assert_eq!(native.code, Some(0), "native failed: {}", native.stderr);
    assert_equal_outputs("custom-json-bom-trailing", &native, &ares);
}

#[test]
fn assemble_list_json_stream_accepts_bom_and_trailing_text() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = parity_fixture("cube10.stl");
    let cube_text = cube.to_string_lossy();
    let json = format!(
        r#"{{"plates":[{{"plate_name":"P","need_arrange":false,"objects":[{{"path":"{}","count":1,"filaments":[1],"pos_x":[60],"pos_y":[60]}}]}}]}}"#,
        cube_text.replace('\\', "\\\\").replace('"', "\\\"")
    );
    for (name, prefix, suffix) in [
        ("bom", b"\xef\xbb\xbf".as_slice(), b"".as_slice()),
        ("trailing", b"".as_slice(), b"\n trailing text".as_slice()),
    ] {
        let (_tmp, n, a) = pair_dirs(name);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(prefix);
        bytes.extend_from_slice(json.as_bytes());
        bytes.extend_from_slice(suffix);
        write_pair(&n, &a, "list.json", &bytes);
        let argv = [
            "--debug",
            "0",
            "--load-assemble-list",
            "list.json",
            "--export-3mf",
            "out.3mf",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        let native = run_native(&runner, &n, &argv);
        let ares = run_ares(&a, None, &argv);
        assert_eq!(
            native.code,
            Some(0),
            "list-json-{name}: native {}",
            native.stderr
        );
        assert_eq!(ares.code, native.code, "list-json-{name}: exit code");
        assert_eq!(ares.stderr, native.stderr, "list-json-{name}: stderr");
        let native_3mf = n.join("out/out.3mf");
        let ares_3mf = a.join("out/out.3mf");
        compare_archive_members(
            &archive_members(&native_3mf),
            &archive_members(&ares_3mf),
            &ares_3mf,
        );
    }
}

#[test]
fn malformed_settings_json_parse_error_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = parity_fixture("cube10.stl");
    let (_tmp, n, a) = pair_dirs("settings");
    let broken = br#"{"accel_to_decel_enable":"1",}"#;
    write_pair(&n, &a, "broken.json", broken);
    let cube_text = cube.to_string_lossy();
    let argv = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--load-settings",
        "broken.json",
        "--load-filaments",
        filament.as_str(),
        cube_text.as_ref(),
    ];
    let _ = settings;
    let native = run_native(&runner, &n, &argv);
    let ares = run_ares(&a, None, &argv);
    assert_eq!(ares.code, native.code, "settings-json: exit code");
    assert_eq!(ares.stderr, native.stderr, "settings-json: stderr");
    if native.files.contains_key("result.json") && ares.files.contains_key("result.json") {
        assert_eq!(
            normalize_result_json(&ares.files["result.json"]),
            normalize_result_json(&native.files["result.json"]),
            "settings-json: result.json"
        );
    }
}

fn patched_project_settings(bytes: &[u8]) -> Vec<u8> {
    let source = parity_fixture("mk4-layer-change/mk4base.3mf");
    let mut archive = zip::ZipArchive::new(Cursor::new(fs::read(source).unwrap())).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut content = Vec::new();
        entry.read_to_end(&mut content).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            content = bytes.to_vec();
        }
        writer
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn three_mf_project_settings_accepts_nlohmann_stream_forms() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source = fs::read(parity_fixture("mk4-layer-change/mk4base.3mf")).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(&source)).unwrap();
    let base = {
        let mut entry = archive.by_name("Metadata/project_settings.config").unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        bytes
    };
    let trimmed = base
        .strip_suffix(&b"\n"[..])
        .unwrap_or(&base)
        .strip_suffix(&b"\r"[..])
        .unwrap_or(&base);
    let open = vec![b'['; 100_000];
    let close = vec![b']'; 100_000];
    let deep = [
        &trimmed[..trimmed.len() - 1],
        &b",\"zzz_deep\":"[..],
        &open[..],
        &close[..],
        &b"}"[..],
    ]
    .concat();
    for (name, payload) in [
        ("trailing", [trimmed, &b" trailing text"[..]].concat()),
        ("second-value", [trimmed, &b"\n{\"a\":1}"[..]].concat()),
        ("nul", [trimmed, &b"\0\0"[..]].concat()),
        ("bom", [&b"\xef\xbb\xbf"[..], trimmed].concat()),
        ("deep-closed", deep),
    ] {
        let label = format!("three-mf-json-{name}");
        let (_tmp, n, a) = pair_dirs(name);
        let project = patched_project_settings(&payload);
        write_pair(&n, &a, "input.3mf", &project);
        let argv = [
            "--debug",
            "0",
            "--slice",
            "0",
            "--outputdir",
            "out",
            "input.3mf",
        ];
        let native = run_native(&runner, &n, &argv);
        let ares = run_ares(&a, None, &argv);
        assert_eq!(native.code, Some(0), "{label}: native {}", native.stderr);
        assert_eq!(ares.code, native.code, "{label}: exit code {}", ares.stderr);
        assert_eq!(
            normalize_result_json(&ares.files["result.json"]),
            normalize_result_json(&native.files["result.json"]),
            "{label}: result.json"
        );
        assert_eq!(
            ares.files.get("out/plate_1.gcode"),
            native.files.get("out/plate_1.gcode"),
            "{label}: gcode"
        );
    }
}
