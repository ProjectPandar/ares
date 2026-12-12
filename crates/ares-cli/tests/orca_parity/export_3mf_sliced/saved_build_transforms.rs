use std::{fs, path::Path};

use quick_xml::{Reader, XmlVersion, events::Event};

use super::super::export_3mf_sliced_rejection::{rewrite_project, xml_element};
use super::{SETTINGS, STL, comparator, invoke, write_inputs};
use crate::OrcaRunner;

pub(super) const MODEL: &str = "3D/3dmodel.model";
#[path = "saved_build_transforms/affine_options.rs"]
mod affine_options;
const PROJECT: &str = "saved.3mf";
const EXPORT: &str = "export.3mf";

#[test]
fn saved_sliced_archive_preserves_tilted_build_instance() {
    check("1 0 0 0 0 1 0 -1 0 128 128 5", true);
}

#[test]
fn saved_sliced_archive_preserves_planar_build_rotation() {
    check("0.8 0.6 0 -0.6 0.8 0 0 0 1 128 128 1", false);
}

#[test]
fn saved_sliced_archive_preserves_scaled_reflection() {
    check("-2 0 0 0 2 0 0 0 2 128 128 2", false);
}

#[test]
fn saved_sliced_archive_preserves_xy_build_shear() {
    check("1 0 0 0.5 1 0 0 0 1 128 128 1", false);
}

fn check(transform: &str, no_brim: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    write_inputs(&source);
    if no_brim {
        // Keep the narrow tilted footprint independent of automatic brim sizing.
        let process = source.join("process.json");
        let mut settings: serde_json::Value =
            serde_json::from_slice(&fs::read(&process).unwrap()).unwrap();
        settings["brim_type"] = serde_json::json!("no_brim");
        fs::write(process, serde_json::to_vec(&settings).unwrap()).unwrap();
    }
    fs::write(source.join(STL), prism_stl()).unwrap();
    let source_argv = [SETTINGS.as_slice(), &["--export-3mf", PROJECT, STL]].concat();
    assert_eq!(invoke(runner.bin(), &source, &source_argv), Some(0));

    let project = rewrite_project(&fs::read(source.join(PROJECT)).unwrap(), |name, xml| {
        if name != MODEL {
            return xml.to_owned();
        }
        let item = xml.lines().find(|line| line.contains("<item ")).unwrap();
        let (_, attr) = item.split_once("transform=\"").unwrap();
        let (old, _) = attr.split_once('"').unwrap();
        xml.replace(item, &item.replace(old, transform))
    });
    let export = |bin: &Path, name: &str| {
        let cwd = root.join(name).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join(PROJECT), &project).unwrap();
        let argv = ["--slice", "1", "--export-3mf", EXPORT, PROJECT];
        assert_eq!(invoke(bin, &cwd, &argv), Some(0), "export in {cwd:?}");
        let outputs = fs::read_dir(&cwd)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name != PROJECT && matches!(name.to_str(), Some(name) if name.ends_with(".3mf") || name.ends_with(".gcode")))
            .collect::<Vec<_>>();
        assert_eq!(outputs, [EXPORT]);
        assert_eq!(fs::read_dir(cwd.join("out")).unwrap().count(), 0);

        let members = comparator::read_members(&cwd.join(EXPORT));
        let model = members.iter().find(|entry| entry.name == MODEL).unwrap();
        assert_build_item(&model.bytes, transform);
        members
    };
    let native = export(runner.bin(), "native");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    comparator::compare_members(native, ares);
}

#[test]
fn saved_sliced_archive_preserves_rotated_second_instance() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = write_rotated_input(&runner, root, "rotated-second", true);
    sliced_archive_matches(&runner, root, "rotated-second", &input, "0");
}

#[test]
fn saved_sliced_archive_arranges_rotated_second_instance() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = write_rotated_input(&runner, root, "rotated-second-arranged", true);
    sliced_archive_matches(&runner, root, "rotated-second-arranged", &input, "1");
}

#[test]
fn saved_sliced_archive_preserves_rotated_single_instance() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = write_rotated_input(&runner, root, "rotated-single", false);
    sliced_archive_matches(&runner, root, "rotated-single", &input, "0");
}

fn format_transform(values: &[f64]) -> String {
    values
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

// Generator: seed a Native unsliced export of the centered asymmetric prism,
// rotate the (second) build item 90 degrees about Z around its own center
// — the item transform the GUI rotate gizmo writes for one instance
// (Selection::rotate, src/slic3r/GUI/Selection.cpp:1343) — duplicate the
// model_instance record when a second instance is wanted, then re-export
// unsliced through Native so the measured input is Native-written.
fn write_rotated_input(runner: &OrcaRunner, root: &Path, label: &str, second: bool) -> Vec<u8> {
    let source = root.join(format!("{label}-source/cwd"));
    fs::create_dir_all(source.join("out")).unwrap();
    write_inputs(&source);
    fs::write(source.join(STL), prism_stl()).unwrap();
    let source_argv = [SETTINGS.as_slice(), &["--export-3mf", PROJECT, STL]].concat();
    assert_eq!(invoke(runner.bin(), &source, &source_argv), Some(0));

    let expected = std::cell::RefCell::new(Vec::new());
    let seed = rewrite_project(
        &fs::read(source.join(PROJECT)).unwrap(),
        |name, xml| match name {
            MODEL => {
                let item = xml.lines().find(|line| line.contains("<item ")).unwrap();
                let (_, attr) = item.split_once("transform=\"").unwrap();
                let (old, _) = attr.split_once('"').unwrap();
                let mut first: Vec<f64> = old
                    .split_whitespace()
                    .map(|value| value.parse::<f64>().unwrap())
                    .collect();
                assert_eq!(first.len(), 12);
                if second {
                    let rotated = [
                        0.0,
                        1.0,
                        0.0,
                        -1.0,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        1.0,
                        first[9] + 60.0,
                        first[10],
                        first[11],
                    ];
                    let mut expected = expected.borrow_mut();
                    expected.push(first.clone());
                    expected.push(rotated.to_vec());
                    let copy = item
                        .replace("00000002-", "00000003-")
                        .replace(old, &format_transform(&rotated));
                    xml.replace(item, &format!("{item}\n{copy}"))
                } else {
                    first[..9].copy_from_slice(&[0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
                    expected.borrow_mut().push(first.clone());
                    xml.replace(item, &item.replace(old, &format_transform(&first)))
                }
            }
            "Metadata/model_settings.config" if second => {
                let instance = xml_element(xml, "model_instance", ">");
                let copy = instance.replace(
                    "key=\"instance_id\" value=\"0\"",
                    "key=\"instance_id\" value=\"1\"",
                );
                xml.replace(instance, &format!("{instance}\n{copy}"))
            }
            _ => xml.to_owned(),
        },
    );
    let resave = root.join(format!("{label}-resave/cwd"));
    fs::create_dir_all(resave.join("out")).unwrap();
    fs::write(resave.join("seed.3mf"), &seed).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &["--arrange", "0", "--export-3mf", PROJECT, "seed.3mf"],
        ),
        Some(0)
    );
    let input = fs::read(resave.join(PROJECT)).unwrap();
    let expected = expected.into_inner();
    let project = ares_core::load_project(&input).unwrap();
    assert_eq!(project.plates().len(), 1);
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert_eq!(object.instances().len(), expected.len());
    for (instance, want) in object.instances().iter().zip(&expected) {
        let got = instance.transform();
        let linear = got.without_translation().to_column_major();
        let identity_linear = linear[0] == 1.0
            && linear[5] == 1.0
            && linear[10] == 1.0
            && [1, 2, 4, 6, 8, 9].iter().all(|index| linear[*index] == 0.0);
        let rotated = want[3] == -1.0;
        if rotated {
            assert!(!identity_linear, "seeded rotation lost");
        } else {
            assert!(identity_linear, "unexpected rotation");
        }
        let offset = got.to_column_major();
        for (got, want) in offset[12..15].iter().zip(&want[9..12]) {
            assert!((got - want).abs() < 1e-9, "{got} != {want}");
        }
    }
    input
}

fn sliced_archive_matches(
    runner: &OrcaRunner,
    root: &Path,
    label: &str,
    input: &[u8],
    arrange: &str,
) {
    let native_cwd = root.join(format!("{label}-native/cwd"));
    let ares_cwd = root.join(format!("{label}-ares/cwd"));
    for dir in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::write(dir.join("input.3mf"), input).unwrap();
    }
    let argv = [
        "--slice",
        "1",
        "--arrange",
        arrange,
        "--export-3mf",
        EXPORT,
        "input.3mf",
    ];
    assert_eq!(invoke(runner.bin(), &native_cwd, &argv), Some(0));
    let native = comparator::read_members(&native_cwd.join(EXPORT));
    assert_eq!(native.len(), 13);
    assert_eq!(
        invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd, &argv),
        Some(0),
        "rotated sliced export failed"
    );
    let actual = comparator::read_members(&ares_cwd.join(EXPORT));
    let plate_json = |members: &[comparator::Member]| {
        members
            .iter()
            .position(|entry| entry.name == "Metadata/plate_1.json")
            .unwrap()
    };
    assert_eq!(
        native[plate_json(&native)].bytes,
        actual[plate_json(&actual)].bytes,
        "plate JSON bytes differ"
    );
    comparator::compare_members(native, actual);
    for cwd in [&native_cwd, &ares_cwd] {
        assert!(!cwd.join("plate_1.gcode").exists());
        assert_eq!(fs::read_dir(cwd.join("out")).unwrap().count(), 0);
    }
}

pub(super) fn assert_build_item(model: &[u8], expected: &str) {
    let matrix = |value: &str| {
        value
            .split_ascii_whitespace()
            .map(|entry| entry.parse::<f64>().unwrap())
            .collect::<Vec<_>>()
    };
    let mut reader = Reader::from_reader(model);
    let mut count = 0;
    loop {
        match reader.read_event().unwrap() {
            Event::Empty(element) if element.local_name().as_ref() == b"item" => {
                let get = |key| {
                    element
                        .try_get_attribute(key)
                        .unwrap()
                        .unwrap()
                        .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
                        .unwrap()
                        .into_owned()
                };
                assert_eq!(get("objectid"), "2");
                assert_eq!(get("printable"), "1");
                assert_eq!(matrix(&get("transform")), matrix(expected));
                count += 1;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    assert_eq!(count, 1);
}

pub(super) fn prism_stl() -> Vec<u8> {
    let outline = [
        [-15.0_f32, -5.0_f32],
        [15.0, -5.0],
        [15.0, 0.0],
        [10.0, 5.0],
        [-15.0, 5.0],
    ];
    let n = outline.len();
    let faces = (1..n - 1)
        .flat_map(|i| [[0, i + 1, i], [n, n + i, n + i + 1]])
        .chain((0..n).flat_map(|i| {
            let next = (i + 1) % n;
            [[i, next, next + n], [i, next + n, i + n]]
        }));
    let mut bytes = vec![0; 80];
    bytes.extend(16_u32.to_le_bytes());
    for face in faces {
        bytes.extend([0; 12]);
        for vertex in face {
            let [x, y] = outline[vertex % n];
            let z: f32 = if vertex < n { -1.0 } else { 1.0 };
            for coordinate in [x, y, z] {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0; 2]);
    }
    bytes
}
