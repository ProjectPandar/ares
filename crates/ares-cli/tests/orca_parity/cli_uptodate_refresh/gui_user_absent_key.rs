//! GUI-style user preset inheritance through `--uptodate-settings`.

use std::{fs, path::Path};

use serde_json::json;

use super::{
    MACHINE, OrcaRunner, PROCESS, ares, artifact_dir, native_gcode, project, settings,
    write_project,
};

#[test]
fn gui_user_process_inherits_project_present_and_absent_keys() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir();
    project(&root);
    stage_gui_process(&root);
    let input = fs::read(root.join("retained.3mf")).unwrap();
    let mut saved = settings(&input).unwrap();
    saved["layer_height"] = json!("0.2");
    write_project(&root, input, &saved);

    let child = root.join("datadir/user/default/process/gui-child.json");
    let refresh = format!("machine.json;{}", child.display());
    let datadir = root.join("datadir");
    let args = [
        "--datadir".to_owned(),
        datadir.display().to_string(),
        "--uptodate".to_owned(),
        "--uptodate-settings".to_owned(),
        refresh,
    ];
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();

    let native = native_gcode((&runner, &root), "native", &args);
    assert_header(&native, "layer_height", "0.21");
    assert_header(&native, "ironing_expansion", "0.42");

    let output = ares((&root, "ares"), &args);
    assert!(
        output.status.success(),
        "Ares stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual = fs::read(root.join("ares/plate_1.gcode")).unwrap();
    assert_header(&actual, "layer_height", "0.21");
    assert_header(&actual, "ironing_expansion", "0.42");
}

fn stage_gui_process(root: &Path) {
    let datadir = root.join("datadir");
    let profiles = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let system = datadir.join("system");
    fs::create_dir_all(&system).unwrap();
    for vendor in ["Prusa", "OrcaFilamentLibrary"] {
        fs::copy(
            profiles.join(format!("{vendor}.json")),
            system.join(format!("{vendor}.json")),
        )
        .unwrap();
        copy_tree(&profiles.join(vendor), &system.join(vendor));
    }

    let user = datadir.join("user/default/process");
    fs::create_dir_all(user.join("base")).unwrap();
    let mut parent: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("process.json")).unwrap()).unwrap();
    parent["from"] = json!("user");
    parent["version"] = json!("2.5.0");
    parent["name"] = json!("GUI Parent Process");
    parent["layer_height"] = json!("0.21");
    parent["ironing_expansion"] = json!("0.42");
    fs::write(
        user.join("base/GUI Parent Process.json"),
        serde_json::to_vec_pretty(&parent).unwrap(),
    )
    .unwrap();

    let child = json!({
        "type": "process",
        "name": PROCESS,
        "from": "user",
        "version": "2.5.0",
        "inherits": "GUI Parent Process"
    });
    fs::write(
        user.join("gui-child.json"),
        serde_json::to_vec_pretty(&child).unwrap(),
    )
    .unwrap();

    let machine = root.join("machine.json");
    assert!(machine.is_file(), "missing full system machine preset");
    assert_eq!(MACHINE, "Prusa MK3S 0.4 nozzle");
}

fn copy_tree(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let destination = target.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &destination);
        } else {
            fs::copy(entry.path(), destination).unwrap();
        }
    }
}

fn assert_header(gcode: &[u8], key: &str, expected: &str) {
    let line = format!("; {key} = {expected}");
    assert!(
        std::str::from_utf8(gcode)
            .unwrap()
            .lines()
            .any(|candidate| candidate == line),
        "missing Native header {line:?}"
    );
}
