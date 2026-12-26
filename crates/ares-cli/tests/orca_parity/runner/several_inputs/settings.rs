//! `--export-settings` with a leading 3MF and other positional inputs
//! (`OrcaSlicer.cpp:6335-6340`): the first project supplies settings while
//! every other input is still admitted and action-combination flags run.
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use super::first_3mf_open_errors::observe_inputs;
use crate::{orca_job_appdir, runner::OrcaRunner};

const S: &[u8] =
    include_bytes!("../../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const H2C: &[u8] = include_bytes!("../../../../../../tests/parity/h2c-startup-hotend.3mf");
const PLAIN: &[u8] =
    include_bytes!("../../../../../../tests/parity/bbl-layer-object-labels/non-bbl.3mf");
const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");

fn without_tower(source: &[u8]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut map: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(&data).unwrap();
            map.remove("wipe_tower_x");
            map.remove("wipe_tower_y");
            data = serde_json::to_vec(&map).unwrap();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn run_case(name: &str, files: &[(&str, Option<&[u8]>)], extra: &[String]) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("several-inputs-settings-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let paths: Vec<_> = files
        .iter()
        .map(|(name, bytes)| {
            let path = inputs.join(name);
            if let Some(bytes) = bytes {
                fs::write(&path, bytes).unwrap();
            }
            path
        })
        .collect();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let mut args = vec!["--export-settings".to_owned(), "out/o.json".to_owned()];
    args.extend(extra.iter().cloned());
    let refs_args = args.iter().map(String::as_str).collect::<Vec<_>>();
    let native = observe_inputs(
        runner.bin(),
        (&root, &job),
        (name, "export", "native"),
        &refs_args,
        &refs,
    );
    let ares = observe_inputs(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        (&root, &job),
        (name, "export", "ares"),
        &refs_args,
        &refs,
    );
    assert_eq!(native, ares, "case {name} at {:?}", root);
}

fn run_export_stl_case(extra: &[&str]) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("several-inputs-settings-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let s = inputs.join("s.3mf");
    let stl = inputs.join("a.stl");
    fs::write(&s, S).unwrap();
    fs::write(&stl, STL).unwrap();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let mut args = vec![
        "--export-settings",
        "out/o.json",
        "--export-stl",
        "--outputdir",
        "out",
    ];
    args.extend(extra);
    let refs = [s.as_path(), stl.as_path()];
    let native = observe_inputs(
        runner.bin(),
        (&root, &job),
        ("export_stl", "export", "native"),
        &args,
        &refs,
    );
    let ares = observe_inputs(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        (&root, &job),
        ("export_stl", "export", "ares"),
        &args,
        &refs,
    );
    assert_eq!(native.rc, ares.rc, "extra {extra:?}");
    assert_eq!(native.stdout, ares.stdout, "extra {extra:?}");
    assert_eq!(native.stderr, ares.stderr, "extra {extra:?}");
    assert_eq!(native.result_json, ares.result_json, "extra {extra:?}");
    assert_eq!(native.files, ares.files, "extra {extra:?}");
    let settings = |obs: &super::first_3mf_open_errors::Observation| {
        obs.contents
            .iter()
            .find(|(name, _)| name.ends_with("out/o.json"))
            .map(|(_, digest)| digest.clone())
    };
    assert_eq!(settings(&native), settings(&ares));
}

#[test]
fn export_settings_accepts_saved_first_and_checks_other_inputs() {
    let no_tower = without_tower(H2C);
    let pc = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/direct-stl-process-compatibility");
    let presets = [
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            pc.join("machine.json").display(),
            pc.join("process.json").display()
        ),
        "--load-filaments".to_owned(),
        pc.join("filament.json").display().to_string(),
    ];
    let empty = Vec::new();
    run_case("s_stl", &[("s.3mf", Some(S)), ("a.stl", Some(STL))], &empty);
    run_case(
        "plain_stl",
        &[("p.3mf", Some(PLAIN)), ("a.stl", Some(STL))],
        &empty,
    );
    run_case(
        "missing",
        &[("s.3mf", Some(S)), ("missing.stl", None)],
        &empty,
    );
    run_case(
        "broken_stl",
        &[("s.3mf", Some(S)), ("broken.stl", Some(b"garbage"))],
        &empty,
    );
    run_case(
        "broken_obj",
        &[("s.3mf", Some(S)), ("broken.obj", Some(b"garbage"))],
        &empty,
    );
    run_case(
        "unknown",
        &[("s.3mf", Some(S)), ("unknown.xyz", Some(b"garbage"))],
        &empty,
    );
    run_case(
        "arrange",
        &[("s.3mf", Some(S)), ("a.stl", Some(STL))],
        &["--arrange".to_owned(), "1".to_owned()],
    );
    run_case(
        "clone",
        &[("s.3mf", Some(S)), ("a.stl", Some(STL))],
        &["--clone-objects".to_owned(), "1,1".to_owned()],
    );
    run_case(
        "presets",
        &[("s.3mf", Some(S)), ("a.stl", Some(STL))],
        &presets,
    );
    run_case(
        "info",
        &[("s.3mf", Some(S)), ("a.stl", Some(STL))],
        &["--info".to_owned()],
    );
    run_export_stl_case(&[]);
    run_export_stl_case(&["--layer-height", "0.16"]);
    run_export_stl_case(&["--info"]);
    run_case(
        "no_tower",
        &[("h.3mf", Some(&no_tower)), ("a.stl", Some(STL))],
        &empty,
    );
}
