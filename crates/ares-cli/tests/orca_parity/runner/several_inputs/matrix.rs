//! Flush-matrix rebuild decisions (`OrcaSlicer.cpp:1824,3866`): non-BBL first
//! 3MFs start at one old nozzle; BBL saved projects carry the archive nozzle count.
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::first_3mf_open_errors::observe_inputs;
use crate::{orca_job_appdir, runner::OrcaRunner};

const E3: &[u8] = include_bytes!("../../../../../../tests/parity/orca_cli_ender3.3mf");
const H2C: &[u8] = include_bytes!("../../../../../../tests/parity/h2c-startup-hotend.3mf");

fn anon(bytes: &[u8]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8_lossy(&data);
            data = text
                .lines()
                .filter(|line| {
                    !line.contains("<metadata name=\"OrcaSlicer\">")
                        && !line.contains("<metadata name=\"Application\">")
                        && !line.contains("<metadata name=\"BambuStudio:3mfVersion\">")
                })
                .collect::<Vec<_>>()
                .join("\n")
                .into_bytes();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn run_case(name: &str, bytes: Vec<u8>, slice: bool, [machine, process, filament]: [&str; 3]) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("several-inputs-matrix-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join(format!("{name}.3mf"));
    fs::write(&input, bytes).unwrap();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles");
    let settings = format!(
        "{};{}",
        p.join(machine).display(),
        p.join(process).display()
    );
    let filament = p.join(filament).display().to_string();
    let mut args = if slice {
        vec![
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
        ]
    } else {
        vec!["--export-settings".to_owned(), "out/o.json".to_owned()]
    };
    args.extend([
        "--load-settings".to_owned(),
        settings,
        "--load-filaments".to_owned(),
        filament,
    ]);
    let refs = args.iter().map(String::as_str).collect::<Vec<_>>();
    let native = observe_inputs(
        runner.bin(),
        (&root, &job),
        (name, "export", "native"),
        &refs,
        &[&input],
    );
    let ares = observe_inputs(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        (&root, &job),
        (name, "export", "ares"),
        &refs,
        &[&input],
    );
    assert_eq!(native, ares, "case {name} at {:?}", root);
}

#[test]
fn non_bbl_first_3mf_one_nozzle_on_two_nozzle_machine_rebuilds() {
    run_case(
        "e3a_x2",
        anon(E3),
        true,
        [
            "BBL/machine/Bambu Lab X2D 0.4 nozzle.json",
            "BBL/process/0.20mm Standard @BBL X2D.json",
            "BBL/filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json",
        ],
    );
}

#[test]
fn saved_bbl_two_nozzles_to_one_rebuilds() {
    run_case(
        "h2c_e3",
        H2C.to_vec(),
        false,
        [
            "Creality/machine/Creality Ender-3 0.4 nozzle.json",
            "Creality/process/0.20mm Standard @Creality Ender3 0.4.json",
            "Creality/filament/CR-PLA @CR-10-all.json",
        ],
    );
}

#[test]
fn saved_bbl_one_nozzle_to_two_rebuilds() {
    run_case(
        "e3_x2",
        E3.to_vec(),
        false,
        [
            "BBL/machine/Bambu Lab X2D 0.4 nozzle.json",
            "BBL/process/0.20mm Standard @BBL X2D.json",
            "BBL/filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json",
        ],
    );
}
