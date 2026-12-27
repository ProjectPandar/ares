use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::super::cli_no_check::run;
use super::{PROJECT, compare, outputs};
use crate::{
    artifacts,
    case_support::export_3mf::{archive_members, compare_archive_members},
    runner::OrcaRunner,
};

const DAMAGED: [(&str, &[u8]); 5] = [
    ("empty", b""),
    ("not-json", b"garbage"),
    ("wrong-type", br#"{"bbox_all":"x","bbox_objects":null}"#),
    ("truncated", br#"{"bbox_all":[1,2"#),
    ("null", b"null"),
];

fn project_with_plate_json(contents: &[u8]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/plate_1.json" {
            continue;
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output
        .start_file(
            "Metadata/plate_1.json",
            zip::write::SimpleFileOptions::DEFAULT,
        )
        .unwrap();
    output.write_all(contents).unwrap();
    output.finish().unwrap().into_inner()
}

fn verify_case(runner: &OrcaRunner, label: &str, contents: &[u8]) {
    let root = tempfile::Builder::new()
        .prefix(&format!("ignored-plate-json-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("project.3mf");
    fs::write(&input, project_with_plate_json(contents)).unwrap();

    let slice_root = root.join("slice");
    let argv: [OsString; 5] = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.clone().into_os_string(),
    ];
    let native = run(runner.bin(), &slice_root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{slice_root:?}");
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &slice_root,
        "ares",
        &argv,
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{slice_root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let expected = outputs(
        &slice_root.join("native/cwd"),
        true,
        &["plate_1.gcode", "plate_2.gcode"],
    );
    let actual = outputs(
        &slice_root.join("ares/cwd"),
        true,
        &["plate_1.gcode", "plate_2.gcode"],
    );
    compare(&expected, &actual, false, &slice_root);

    let export_root = root.join("export");
    let argv: [OsString; 3] = [
        "--export-3mf".into(),
        "out.3mf".into(),
        input.clone().into_os_string(),
    ];
    let native = run(runner.bin(), &export_root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{export_root:?}");
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &export_root,
        "ares",
        &argv,
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{export_root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let core_members = |path: &Path| {
        archive_members(path)
            .into_iter()
            .filter(|(name, _)| {
                !name.ends_with(".png")
                    && name != "_rels/.rels"
                    && name != "Metadata/model_settings.config"
            })
            .collect::<Vec<_>>()
    };
    let native_members = core_members(&export_root.join("native/cwd/out.3mf"));
    assert!(
        native_members
            .iter()
            .all(|(name, _)| name != "Metadata/plate_1.json"),
        "{export_root:?}"
    );
    let ares_archive = export_root.join("ares/cwd/out.3mf");
    let ares_members = core_members(&ares_archive);
    assert!(
        ares_members
            .iter()
            .all(|(name, _)| name != "Metadata/plate_1.json"),
        "{export_root:?}"
    );
    compare_archive_members(&native_members, &ares_members, &ares_archive);

    let info_root = root.join("info");
    let argv: [OsString; 2] = ["--info".into(), input.into_os_string()];
    let native = run(runner.bin(), &info_root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{info_root:?}");
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &info_root,
        "ares",
        &argv,
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{info_root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "{info_root:?}");
    assert_eq!(ares.stderr, native.stderr, "{info_root:?}");
}

#[test]
fn damaged_plate_json_is_ignored_across_slice_export_and_info() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, contents) in DAMAGED {
        verify_case(&runner, label, contents);
    }
}
