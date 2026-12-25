//! Saved-first positional inputs keep project settings under loaded presets
//! (`OrcaSlicer.cpp:1724-2002,2750-2812`) and still gate a non-BBL project's
//! embedded process against a loaded printer (`:2922-3004`).
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::first_3mf_open_errors::observe_inputs;
use crate::{orca_job_appdir, runner::OrcaRunner};

const TP: &[u8] =
    include_bytes!("../../../../../../tests/parity/validation/print-bed-two-plates.3mf");
const E3: &[u8] = include_bytes!("../../../../../../tests/parity/orca_cli_ender3.3mf");
const S: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");

fn rewrite(source: &[u8], change: impl Fn(&str) -> String) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "3D/3dmodel.model" {
            data = change(&String::from_utf8_lossy(&data)).into_bytes();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn plain(bytes: &[u8]) -> Vec<u8> {
    rewrite(bytes, |xml| {
        let xml = xml.replace(
            "<metadata name=\"Application\">BambuStudio",
            "<metadata name=\"Application\">PrusaSlicer",
        );
        let mut out = String::new();
        let mut skip = false;
        for line in xml.lines() {
            if line.contains("<metadata name=\"OrcaSlicer\">") {
                continue;
            }
            if line.contains("<metadata name=\"Application\">") {
                skip = false;
            }
            if skip {
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        out
    })
}

fn anon(bytes: &[u8]) -> Vec<u8> {
    rewrite(bytes, |xml| {
        xml.lines()
            .filter(|line| {
                !line.contains("<metadata name=\"OrcaSlicer\">")
                    && !line.contains("<metadata name=\"Application\">")
                    && !line.contains("<metadata name=\"BambuStudio:3mfVersion\">")
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    })
}

fn profiles() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles")
}

#[test]
fn saved_first_keeps_project_settings_and_checks_embedded_process() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("several-inputs-saved-first-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let two_path = inputs.join("two.3mf");
    fs::write(&two_path, plain(TP)).unwrap();
    let e3a_path = inputs.join("e3a.3mf");
    fs::write(&e3a_path, anon(E3)).unwrap();
    let s_path = inputs.join("cube10.stl");
    fs::write(&s_path, S).unwrap();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let p = profiles();
    let en = [
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            p.join("Creality/machine/Creality Ender-3 0.4 nozzle.json")
                .display(),
            p.join("Creality/process/0.20mm Standard @Creality Ender3 0.4.json")
                .display()
        ),
        "--load-filaments".to_owned(),
        format!(
            "{};{}",
            p.join("Creality/filament/CR-PLA @CR-10-all.json").display(),
            p.join("Creality/filament/CR-PLA @CR-10-all.json").display()
        ),
    ];
    let x2 = [
        "--load-settings".to_owned(),
        p.join("BBL/machine/Bambu Lab X2D 0.4 nozzle.json")
            .display()
            .to_string(),
        "--load-filaments".to_owned(),
        format!(
            "{};{}",
            p.join("BBL/filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json")
                .display(),
            p.join("BBL/filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json")
                .display()
        ),
    ];
    let base: Vec<String> = ["--slice", "0", "--outputdir", "out"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let mut en_args = base.clone();
    en_args.extend(en.iter().cloned());
    let native = observe_inputs(
        runner.bin(),
        (&root, &job),
        ("a", "slice0", "native"),
        &en_args.iter().map(String::as_str).collect::<Vec<_>>(),
        &[&two_path, &s_path],
    );
    let ares = observe_inputs(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        (&root, &job),
        ("a", "slice0", "ares"),
        &en_args.iter().map(String::as_str).collect::<Vec<_>>(),
        &[&two_path, &s_path],
    );
    assert_eq!(native, ares, "at {:?}", root);
    let mut x2_args = base.clone();
    x2_args.extend(x2.iter().cloned());
    let native = observe_inputs(
        runner.bin(),
        (&root, &job),
        ("b", "slice0", "native"),
        &x2_args.iter().map(String::as_str).collect::<Vec<_>>(),
        &[&e3a_path, &two_path],
    );
    let ares = observe_inputs(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        (&root, &job),
        ("b", "slice0", "ares"),
        &x2_args.iter().map(String::as_str).collect::<Vec<_>>(),
        &[&e3a_path, &two_path],
    );
    assert_eq!(native.rc, ares.rc, "at {:?}", root);
    let result = |obs: &super::first_3mf_open_errors::Observation| {
        obs.result_json
            .as_ref()
            .unwrap()
            .1
            .as_object()
            .unwrap()
            .clone()
    };
    let (native_result, ares_result) = (result(&native), result(&ares));
    assert_eq!(native_result["return_code"], -17);
    assert_eq!(ares_result["return_code"], -17);
    assert_eq!(native_result["error_string"], ares_result["error_string"]);
}
