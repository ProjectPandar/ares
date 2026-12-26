use std::{fs, io, path::Path, process::Command};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const CUBE: &[u8] = include_bytes!("../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
const GUEST: &str = include_str!("../../ares-plugin-host/tests/fixtures/append_scoped_comment.wat");
const UUID: &str = "1c53a7e0-7ccf-4f59-9f05-3ee741486b16";
const CAPABILITY: &str = "append-comment";
const MODULE_FLAG: &str = "--ares-wasm-plugin";
const JS_MODULE_FLAG: &str = "--ares-js-plugin";
const DECLARATION_FLAG: &str = "--ares-plugin-declaration";

fn selection(mode: i32) -> Value {
    json!({
        "plugins": [format!("Comment Tools;{UUID};{CAPABILITY}")],
        "slicing_pipeline_plugin": [CAPABILITY],
        "print_plugin_config_overrides": json!([{
            "plugin_key": UUID,
            "capability": CAPABILITY,
            "capability_type": "slicing-pipeline",
            "plugin_version": "1.0.0",
            "cap_config": {"mode": mode},
        }]).to_string(),
    })
}

fn cli_selection(mode: i32) -> String {
    let mut settings = selection(mode);
    // Orca string vectors quote an element containing semicolons.
    settings["plugins"] = json!(settings["plugins"][0].to_string());
    settings.to_string()
}

fn write_selected_project(path: &Path) {
    let mut archive = ZipArchive::new(io::Cursor::new(CUBE)).unwrap();
    let mut project = ZipWriter::new(fs::File::create(path).unwrap());
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        project
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(entry).unwrap();
            let entries = selection(7);
            settings
                .as_object_mut()
                .unwrap()
                .extend(entries.as_object().unwrap().clone());
            serde_json::to_writer(&mut project, &settings).unwrap();
        } else {
            io::copy(&mut entry, &mut project).unwrap();
        }
    }
    project.finish().unwrap();
}

fn declaration() -> Value {
    json!({
        "reference": {"name": "Comment Tools", "uuid": UUID, "capability": CAPABILITY},
        "version": "1.0.0",
        "options": [
            {"key": "enabled", "label": "Enabled", "tooltip": "", "scope": "filament",
             "kind": {"type": "boolean", "default": true}},
            {"key": "mode", "label": "Mode", "tooltip": "", "scope": "print",
             "kind": {"type": "integer", "default": 2, "range": {"min": 1, "max": 8}}},
            {"key": "mode", "label": "Mode", "tooltip": "", "scope": "printer",
             "kind": {"type": "text", "default": "fast"}},
        ],
    })
}

fn write_guest(dir: &Path) {
    fs::write(dir.join("guest.wasm"), wat::parse_str(GUEST).unwrap()).unwrap();
    fs::write(dir.join("guest.json"), declaration().to_string()).unwrap();
}

fn cli(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ares"));
    command.current_dir(dir);
    command
}

fn slice(dir: &Path, input: &str, output: &str) -> Command {
    let mut command = cli(dir);
    command.args(["slice", "--resources-dir", ".", "-o", output, input]);
    command
}

fn attach(command: &mut Command) -> &mut Command {
    command.args([MODULE_FLAG, "guest.wasm", DECLARATION_FLAG, "guest.json"])
}

fn succeeds(command: &mut Command) {
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn fails(command: &mut Command, diagnostic: &str) {
    let result = command.output().unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        !result.status.success() && stderr.contains(diagnostic),
        "{stderr}"
    );
}

fn fails_setup(command: &mut Command, flag: &str) {
    let result = command.output().unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    let expected = format!("Invalid option {flag}\n\nsetup params error\n");
    assert_eq!(result.status.code(), Some(254), "{stderr}");
    assert_eq!(stderr.as_ref(), expected.as_str());
}

#[test]
fn attached_wasm_edits_final_gcode_using_scoped_project_and_cli_values() {
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("plugin-attachment");
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("plain.3mf"), CUBE).unwrap();
    write_selected_project(&work.join("selected.3mf"));
    write_guest(&work);

    succeeds(&mut slice(&work, "plain.3mf", "plain.gcode"));
    succeeds(&mut slice(&work, "selected.3mf", "unattached.gcode"));
    succeeds(attach(&mut slice(&work, "plain.3mf", "unselected.gcode")));
    succeeds(attach(&mut slice(&work, "selected.3mf", "edited.gcode")));
    let overrides = cli_selection(7);
    succeeds(
        attach(&mut slice(&work, "plain.3mf", "overridden.gcode"))
            .args(["--overrides", &overrides]),
    );

    let plain = fs::read(work.join("plain.gcode")).unwrap();
    let unattached = fs::read(work.join("unattached.gcode")).unwrap();
    assert!(fs::read(work.join("unselected.gcode")).unwrap() == plain);
    let edited = fs::read(work.join("edited.gcode")).unwrap();
    let overridden = fs::read(work.join("overridden.gcode")).unwrap();
    assert!(edited == [unattached.as_slice(), b"\n; scoped options received\n"].concat());
    // Config blocks preserve the user's settings. Take the CLI-overridden export as its own control.
    succeeds(slice(&work, "plain.3mf", "override-control.gcode").args(["--overrides", &overrides]));
    let override_control = fs::read(work.join("override-control.gcode")).unwrap();
    assert!(
        overridden
            == [
                override_control.as_slice(),
                b"\n; scoped options received\n"
            ]
            .concat()
    );
    eprintln!("Outputs in {}", work.display());
}

#[test]
fn a_selected_guest_trap_keeps_the_gcode_destination_untouched() {
    let work = tempfile::tempdir().unwrap();
    let dir = work.path();
    write_selected_project(&dir.join("selected.3mf"));
    write_guest(dir);
    let overrides = cli_selection(8);

    let destination = dir.join("output.gcode");
    for prior in [None, Some(b"prior contents".as_slice())] {
        if let Some(contents) = prior {
            fs::write(&destination, contents).unwrap();
        }
        fails(
            attach(&mut slice(dir, "selected.3mf", "output.gcode"))
                .args(["--overrides", &overrides]),
            "WASM plugin trapped",
        );
        if let Some(contents) = prior {
            assert_eq!(fs::read(&destination).unwrap(), contents);
        } else {
            assert!(!destination.exists());
        }
    }
}

#[test]
fn attachment_flags_require_a_pair_and_a_single_plate_3mf_slice() {
    let work = tempfile::tempdir().unwrap();
    let dir = work.path();
    fails(
        slice(dir, "input.3mf", "output.gcode").args([MODULE_FLAG, "guest.wasm"]),
        DECLARATION_FLAG,
    );
    fails(
        slice(dir, "input.3mf", "output.gcode").args([DECLARATION_FLAG, "guest.json"]),
        MODULE_FLAG,
    );
    for input in ["input.stl", "input.step"] {
        fails(
            attach(&mut slice(dir, input, "output.gcode")),
            "single-plate 3MF",
        );
    }
    for args in [
        &["slice", "input.3mf", "--slice", "1", "--outputdir", "."][..],
        &["slice", "input.3mf", "--export-stl"],
        &["slice", "input.3mf", "--assemble", "-o", "output.gcode"],
    ] {
        fails(attach(cli(dir).args(args)), "single-plate 3MF");
    }
    let direct_flags: [(&[&str], &str); 5] = [
        (
            &[MODULE_FLAG, "guest.wasm", DECLARATION_FLAG, "guest.json"],
            MODULE_FLAG,
        ),
        (&[MODULE_FLAG, "guest.wasm"], MODULE_FLAG),
        (&[DECLARATION_FLAG, "guest.json"], DECLARATION_FLAG),
        (&[JS_MODULE_FLAG, "guest.js"], JS_MODULE_FLAG),
        (
            &[JS_MODULE_FLAG, "guest.js", DECLARATION_FLAG, "guest.json"],
            JS_MODULE_FLAG,
        ),
    ];
    for (flags, flag) in direct_flags {
        let mut command = cli(dir);
        command.args(["input.3mf", "--slice", "1", "--outputdir", "."]);
        fails_setup(command.args(flags), flag);
    }
}

#[test]
fn invalid_attachment_inputs_fail_before_writing_gcode() {
    let work = tempfile::tempdir().unwrap();
    let dir = work.path();
    write_selected_project(&dir.join("selected.3mf"));
    write_guest(dir);
    let selected = || slice(dir, "selected.3mf", "output.gcode");

    let mut mismatch = declaration();
    mismatch["reference"]["capability"] = json!("another-capability");
    fs::write(dir.join("guest.json"), mismatch.to_string()).unwrap();
    fails(attach(&mut selected()), "not attached");
    fs::write(dir.join("guest.json"), b"{").unwrap();
    fails(attach(&mut selected()), "guest.json");
    fs::write(dir.join("guest.json"), declaration().to_string()).unwrap();
    fs::write(dir.join("guest.wasm"), b"invalid module").unwrap();
    fails(attach(&mut selected()), "guest.wasm");
    assert!(!dir.join("output.gcode").exists());
}

#[test]
fn invalid_js_declaration_reports_declaration_file_before_runner() {
    let work = tempfile::tempdir().unwrap();
    let dir = work.path();
    write_selected_project(&dir.join("selected.3mf"));
    fs::write(dir.join("guest.js"), "function gcodePostProcess() {}").unwrap();

    let attach_js = || {
        let mut command = slice(dir, "selected.3mf", "output.gcode");
        command.args([JS_MODULE_FLAG, "guest.js", DECLARATION_FLAG, "guest.json"]);
        command
    };

    fs::write(dir.join("guest.json"), b"{").unwrap();
    let malformed = attach_js().output().unwrap();
    let stderr = String::from_utf8_lossy(&malformed.stderr);
    assert!(!malformed.status.success(), "{stderr}");
    assert!(stderr.contains("guest.json"), "{stderr}");
    assert!(!stderr.contains("ares-gcode-js-runner.wasm"), "{stderr}");

    let mut invalid_default = declaration();
    invalid_default["options"][1]["kind"]["default"] = json!(99);
    fs::write(dir.join("guest.json"), invalid_default.to_string()).unwrap();
    let out_of_range = attach_js().output().unwrap();
    let stderr = String::from_utf8_lossy(&out_of_range.stderr);
    assert!(!out_of_range.status.success(), "{stderr}");
    assert!(stderr.contains("guest.json"), "{stderr}");
    assert!(!stderr.contains("ares-gcode-js-runner.wasm"), "{stderr}");

    let mut perimeters = declaration();
    perimeters["step"] = json!("perimeters");
    fs::write(dir.join("guest.json"), perimeters.to_string()).unwrap();
    fs::write(dir.join("guest.js"), [0xff, 0xfe]).unwrap();
    let invalid_utf8 = attach_js().output().unwrap();
    let stderr = String::from_utf8_lossy(&invalid_utf8.stderr);
    assert!(!invalid_utf8.status.success(), "{stderr}");
    assert!(stderr.contains("guest.js"), "{stderr}");
    assert!(!stderr.contains("guest.json"), "{stderr}");
    assert!(!stderr.contains("ares-gcode-js-runner.wasm"), "{stderr}");

    assert!(!dir.join("output.gcode").exists());
}
