use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner,
    runner::{repo_root, stages},
};

pub(super) fn resave(runner: &OrcaRunner, input: &Path) {
    stages::run_live(
        runner.bin(),
        [
            "--export-3mf".to_owned(),
            "saved.3mf".to_owned(),
            input.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        runner.work_dir(),
    )
    .unwrap();
}

// Duplicate one triangle in the first volume. Its sibling or second instance
// must survive repair even though the assembled object has disconnected shells.
fn duplicate_face(runner: &OrcaRunner, input: &Path) {
    let mut archive = ZipArchive::new(fs::File::open(input).unwrap()).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut changed = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if changed || !entry.name().starts_with("3D/Objects/") || !entry.name().ends_with(".model")
        {
            writer.raw_copy_file(entry).unwrap();
            continue;
        }
        writer
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let first = xml.find("<triangle ").unwrap();
        let end = first + xml[first..].find("/>").unwrap() + 2;
        writer.write_all(&xml.as_bytes()[..end]).unwrap();
        writer.write_all(&xml.as_bytes()[first..]).unwrap();
        changed = true;
    }
    assert!(changed);
    fs::write(
        runner.work_dir().join("saved.3mf"),
        writer.finish().unwrap().into_inner(),
    )
    .unwrap();
}

macro_rules! project {
    ($case:ident, $prepare:ident, $fixture:literal, $filename:literal) => {
        mod $case {
            fn compare(plural: bool, repair: bool) {
                let Some(runner) = super::OrcaRunner::from_env().unwrap() else {
                    return;
                };
                let input = super::repo_root().join("tests/parity").join($fixture);
                super::$prepare(&runner, &input);
                super::super::compare_prepared_project(
                    &runner,
                    stringify!($case),
                    plural,
                    repair,
                    &[$filename],
                );
            }

            #[test]
            fn export_stl_with_repair() {
                compare(false, true);
            }

            #[test]
            fn export_stls_with_repair() {
                compare(true, true);
            }

            #[test]
            fn export_stl_without_repair() {
                compare(false, false);
            }

            #[test]
            fn export_stls_without_repair() {
                compare(true, false);
            }
        }
    };
}

project!(
    block_hole,
    resave,
    "hole-to-polyhole/block-hole.3mf",
    "obj_1_block-hole.stl"
);
project!(
    block_hole_noisy,
    resave,
    "hole-to-polyhole/block-hole-noisy.3mf",
    "obj_1_block-hole.stl"
);
project!(
    twisted,
    resave,
    "hole-to-polyhole/twisted-43-sincos.3mf",
    "obj_1_block-hole.stl"
);
project!(
    untwisted,
    resave,
    "hole-to-polyhole/untwisted-fine-radius.3mf",
    "obj_1_block-hole.stl"
);
project!(
    leading_special,
    resave,
    "instance-name-sanitize/leading-special-target.3mf",
    "obj_1_!__probe.stl"
);
project!(
    plain_name,
    resave,
    "instance-name-sanitize/plain-name-control.3mf",
    "obj_1_probe.stl"
);
project!(
    kobra,
    resave,
    "kobra-wipe-before-external/kobra-witness.3mf",
    "obj_1_block-hole.obj.stl"
);
project!(
    two_parts,
    duplicate_face,
    "sliced-part-source-offsets/two-independent-parts.3mf",
    "obj_1_Probe.stl"
);
project!(
    two_instances,
    duplicate_face,
    "belt-placement/along.3mf",
    "obj_1_cube10.stl"
);
