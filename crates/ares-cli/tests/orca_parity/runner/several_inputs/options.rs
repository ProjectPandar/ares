//! Per-file CLI options with mixed positional formats (`OrcaSlicer.cpp:1677-1749,1925-1980`)
//! and a plate selection outside the loaded plates (`:5291-5295`).
use std::path::Path;

use super::flag::{File, compare};
use crate::case_support::cli_non_bbl_3mf::without_generator_tags;

const PRISM: &[u8] =
    include_bytes!("../../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const ENDER: &[u8] =
    include_bytes!("../../../../../../tests/parity/bbl-layer-object-labels/non-bbl.3mf");
const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const OBJ: &[u8] = include_bytes!("../../../../../../tests/parity/export-stl-direct/cube.obj");
const AMF: &[u8] = include_bytes!("../../../../../../tests/parity/export-stl-direct/cube.amf");
const DRC: &[u8] = include_bytes!("../../../../../../tests/parity/drc/cube_sequential.drc");

/// Compares slices which load one machine, one process and `filaments` equal filament files.
fn compare_presets(profiles: [&str; 3], filaments: usize, cases: &[(&str, &[File<'_>], &[&str])]) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let [machine, process, filament] = profiles.map(|path| repo.join(path).display().to_string());
    let settings = format!("{machine};{process}");
    let filaments = vec![filament; filaments].join(";");
    let load = [
        "--slice",
        "0",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
    ];
    for (name, files, extra) in cases {
        compare(&[(name, files, &[&load[..], extra].concat())]);
    }
}

const PRUSA: [&str; 3] = [
    "tests/parity/direct-stl-process-compatibility/machine.json",
    "tests/parity/direct-stl-process-compatibility/process.json",
    "tests/parity/direct-stl-process-compatibility/filament.json",
];
const CREALITY: [&str; 3] = [
    "OrcaSlicer/resources/profiles/Creality/machine/Creality Ender-3 0.4 nozzle.json",
    "OrcaSlicer/resources/profiles/Creality/process/0.20mm Standard @Creality Ender3 0.4.json",
    "OrcaSlicer/resources/profiles/Creality/filament/CR-PLA @CR-10-all.json",
];

#[test]
fn clone_objects_applies_to_every_model_format() {
    let plain = without_generator_tags(ENDER);
    compare_presets(
        PRUSA,
        1,
        &[
            (
                "stl and obj",
                &[("a.stl", STL), ("b.obj", OBJ)],
                &["--clone-objects", "1,3"],
            ),
            (
                "amf and stl",
                &[("a.amf", AMF), ("b.stl", STL)],
                &["--clone-objects", "2,2"],
            ),
            (
                "obj and drc",
                &[("a.obj", OBJ), ("b.drc", DRC)],
                &["--clone-objects", "1,1"],
            ),
            (
                "stl and a plain project",
                &[("a.stl", STL), ("b.3mf", &plain)],
                &["--clone-objects", "1,2"],
            ),
            (
                "stl and a plain project with kept slot",
                &[("a.stl", STL), ("b.3mf", &plain)],
                &["--clone-objects", "1,2", "--load-filament-ids", "1,0"],
            ),
            ("one obj", &[("a.obj", OBJ)], &["--clone-objects", "3"]),
            (
                "too many clones before a refused project",
                &[("a.stl", STL), ("b.3mf", ENDER)],
                &["--clone-objects", "513,1"],
            ),
        ],
    );
}

#[test]
fn filament_ids_apply_to_every_model_format() {
    // Move the cube onto the bed: `--arrange 0` keeps file coordinates.
    let centred: String = std::str::from_utf8(OBJ)
        .unwrap()
        .lines()
        .map(|line| match line.strip_prefix("v ") {
            Some(point) => {
                let mut axes = point.split(' ').map(|axis| axis.parse::<f64>().unwrap());
                let [x, y, z] = std::array::from_fn(|_| axes.next().unwrap());
                format!("v {} {} {z}\n", x + 60.0, y + 60.0)
            }
            None => format!("{line}\n"),
        })
        .collect();
    let centred = centred.as_bytes();
    compare_presets(
        CREALITY,
        2,
        &[
            (
                "one obj",
                &[("a.obj", centred)],
                &["--load-filament-ids", "2", "--arrange", "0"],
            ),
            (
                "obj and amf",
                &[("a.obj", centred), ("b.amf", AMF)],
                &["--load-filament-ids", "2,2", "--arrange", "0"],
            ),
            (
                "id above the loaded filaments",
                &[("a.stl", STL), ("b.obj", OBJ)],
                &["--load-filament-ids", "1,3"],
            ),
        ],
    );
}

#[test]
fn leading_3mf_refuses_clones_and_filament_ids() {
    let saved: &[File<'_>] = &[("p.3mf", PRISM), ("a.stl", STL)];
    let untagged = without_generator_tags(ENDER);
    let plain: &[File<'_>] = &[("p.3mf", &untagged), ("a.obj", OBJ)];
    compare_presets(
        PRUSA,
        1,
        &[
            ("saved clones", saved, &["--clone-objects", "1,1"]),
            ("saved ids", saved, &["--load-filament-ids", "1,1"]),
            ("plain clones", plain, &["--clone-objects", "1,2"]),
            ("plain ids", plain, &["--load-filament-ids", "1,1"]),
        ],
    );
}

#[test]
fn negative_plate_selection_reports_invalid_parameters() {
    compare(&[
        (
            "saved and stl",
            &[("p.3mf", PRISM), ("a.stl", STL)],
            &["--slice", "-1"],
        ),
        (
            "stl and obj",
            &[("a.stl", STL), ("b.obj", OBJ)],
            &["--slice", "-1"],
        ),
    ]);
}
