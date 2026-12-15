use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::super::export_3mf_sliced::{comparator, invoke};
use crate::OrcaRunner;

const SLICED_ARGV: [&str; 7] = [
    "--slice",
    "1",
    "--arrange",
    "0",
    "--export-3mf",
    "export.3mf",
    "input.3mf",
];

pub(super) const BLOCKER_MESH: &str = include_str!("saved_support_blocker_mesh.xml");
const BRIDGE_BLOCKER_MESH: &str = include_str!("saved_support_blocker_bridge_mesh.xml");

// Canonicalize a tracked GUI-saved fixture through an unsliced Native
// re-export so the measured input is Native-written, exactly like the
// saved-project match tests. Returns the seed bytes.
fn write_resaved_input(runner: &OrcaRunner, root: &Path, label: &str, fixture: &[u8]) -> Vec<u8> {
    let resave = root.join(format!("{label}-resave/cwd"));
    fs::create_dir_all(resave.join("out")).unwrap();
    fs::write(resave.join("fixture.3mf"), fixture).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &["--arrange", "0", "--export-3mf", "saved.3mf", "fixture.3mf"],
        ),
        Some(0),
        "{label} resave failed"
    );
    let input = fs::read(resave.join("saved.3mf")).unwrap();
    let _project = ares_core::load_project(&input).unwrap();
    input
}

// Add one support blocker volume (component, split mesh, part record) —
// the archive-level image of "Add support blocker" in the GUI. The
// result is re-saved through Native before it is measured.
pub(super) fn add_support_blocker(fixture: &[u8], blocker_mesh: &str) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut members = Vec::new();
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        members.push((name, bytes));
    }
    let component = r#"<component p:path="/3D/Objects/blocker.model" objectid="3" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>"#;
    let part = concat!(
        r#"<part id="3" subtype="support_blocker">"#,
        r#"<metadata key="name" value="blocker"/>"#,
        r#"<metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/></part>"#
    );
    let relationship = concat!(
        r#"<Relationship Target="/3D/Objects/blocker.model" Id="rel-blocker" "#,
        r#"Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>"#
    );
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in &members {
        let mut bytes = bytes.clone();
        if name == "Metadata/model_settings.config" {
            let mut text = String::from_utf8(bytes).unwrap();
            let index = text.rfind("</object>").expect("object record expected");
            text.insert_str(index, part);
            bytes = text.into_bytes();
        } else if name == "3D/3dmodel.model" {
            let mut text = String::from_utf8(bytes).unwrap();
            assert!(text.contains("</components>"), "components expected");
            text = text.replacen("</components>", &format!("{component}</components>"), 1);
            bytes = text.into_bytes();
        } else if name == "3D/_rels/3dmodel.model.rels" {
            let mut text = String::from_utf8(bytes).unwrap();
            assert!(text.contains("</Relationships>"), "relationships expected");
            text = text.replacen(
                "</Relationships>",
                &format!("{relationship}</Relationships>"),
                1,
            );
            bytes = text.into_bytes();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer
        .start_file("3D/Objects/blocker.model", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(blocker_mesh.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

// Export the synthetic bridge STL through Native with support enabled
// (tree(auto)), the unsliced archive a GUI save of that state loads back.
// Returns the Native-written control bytes.
fn write_bridge_input(runner: &OrcaRunner, root: &Path, label: &str) -> Vec<u8> {
    let src = root.join(format!("{label}-src/cwd"));
    fs::create_dir_all(src.join("out")).unwrap();
    fs::write(
        src.join("bridge.stl"),
        include_bytes!("../../../../../tests/parity/support-blocker-sliced/bridge.stl"),
    )
    .unwrap();
    fs::write(
        src.join("machine.json"),
        include_bytes!("../../../../../tests/parity/support-blocker-sliced/bridge-machine.json"),
    )
    .unwrap();
    fs::write(
        src.join("process.json"),
        include_bytes!("../../../../../tests/parity/support-blocker-sliced/bridge-process.json"),
    )
    .unwrap();
    fs::write(
        src.join("filament.json"),
        include_bytes!("../../../../../tests/parity/support-blocker-sliced/bridge-filament.json"),
    )
    .unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &src,
            &[
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "--export-3mf",
                "saved.3mf",
                "bridge.stl",
            ],
        ),
        Some(0),
        "{label} STL export failed"
    );
    fs::read(src.join("saved.3mf")).unwrap()
}

fn assert_sliced_match(runner: &OrcaRunner, root: &Path, label: &str, input: &[u8]) {
    let native_cwd = root.join(format!("{label}-native/cwd"));
    let ares_cwd = root.join(format!("{label}-ares/cwd"));
    for dir in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::write(dir.join("input.3mf"), input).unwrap();
    }
    assert_eq!(invoke(runner.bin(), &native_cwd, &SLICED_ARGV), Some(0));
    let native = comparator::read_members(&native_cwd.join("export.3mf"));
    assert_eq!(native.len(), 13);
    assert_eq!(
        invoke(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &ares_cwd,
            &SLICED_ARGV
        ),
        Some(0),
        "sliced export failed"
    );
    let actual = comparator::read_members(&ares_cwd.join("export.3mf"));
    let gcode = &actual
        .iter()
        .find(|entry| entry.name == "Metadata/plate_1.gcode")
        .unwrap()
        .bytes;
    assert_eq!(
        std::str::from_utf8(gcode)
            .unwrap()
            .split('\n')
            .filter(|line| line.starts_with("; generated by "))
            .collect::<Vec<_>>(),
        [concat!(
            "; generated by OrcaSlicer Ares-",
            env!("CARGO_PKG_VERSION"),
            " on 1980-01-01 at 00:00:00"
        )]
    );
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

#[test]
fn cli_saved_sliced_3mf_with_one_support_blocker_volume_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixture = include_bytes!(
        "../../../../../tests/parity/support-blocker-sliced/x1c-porch-support-enabled.3mf"
    );
    let seeded = add_support_blocker(fixture, BLOCKER_MESH);
    let input = write_resaved_input(&runner, root, "blocker", &seeded);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert_eq!(
        object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ares_core::ProjectVolumeType::SupportBlocker)
            .count(),
        1
    );
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    assert_sliced_match(&runner, root, "blocker", &input);
}

#[test]
fn cli_saved_sliced_3mf_without_support_blocker_volume_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixture = include_bytes!(
        "../../../../../tests/parity/support-blocker-sliced/x1c-porch-support-enabled.3mf"
    );
    let input = write_resaved_input(&runner, root, "blocker-control", fixture);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert!(
        !object
            .volumes()
            .iter()
            .any(|volume| volume.volume_type() == ares_core::ProjectVolumeType::SupportBlocker)
    );
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    assert_sliced_match(&runner, root, "blocker-control", &input);
}

#[test]
fn cli_saved_sliced_3mf_bridge_with_one_support_blocker_volume_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let control = write_bridge_input(&runner, root, "bridge-blocker");
    let seeded = add_support_blocker(&control, BRIDGE_BLOCKER_MESH);
    let input = write_resaved_input(&runner, root, "bridge-blocker", &seeded);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert_eq!(
        object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ares_core::ProjectVolumeType::SupportBlocker)
            .count(),
        1
    );
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    assert_sliced_match(&runner, root, "bridge-blocker", &input);
}

#[test]
fn cli_saved_sliced_3mf_bridge_without_support_blocker_volume_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let control = write_bridge_input(&runner, root, "bridge-blocker-control");
    let input = write_resaved_input(&runner, root, "bridge-blocker-control", &control);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert!(
        !object
            .volumes()
            .iter()
            .any(|volume| volume.volume_type() == ares_core::ProjectVolumeType::SupportBlocker)
    );
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    assert_sliced_match(&runner, root, "bridge-blocker-control", &input);
}
