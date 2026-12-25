use std::{fs::File, io::Write, panic::catch_unwind, path::Path};

use zip::{ZipWriter, write::SimpleFileOptions};

use super::{archive_members, compare_archive_members};

const SETTINGS: &str = "Metadata/model_settings.config";
const OTHER: &str = "Metadata/other.config";
const FIRST: &str = "  <object id=\"3\">\n    <part id=\"1\"/>\n  </object>\n";
const SECOND: &str = "  <object id=\"5\">\n    <part id=\"2\"/>\n  </object>\n";
const PLATE_A: &str = "  <plate>\n    <model_instance><metadata key=\"object_id\" value=\"3\"/></model_instance>\n  </plate>\n";
const PLATE_B: &str = "  <plate>\n    <model_instance><metadata key=\"object_id\" value=\"5\"/></model_instance>\n  </plate>\n";
const ASSEMBLE_FIRST: &str = "    <assemble_item object_id=\"3\" instance_id=\"0\"/>\n";
const ASSEMBLE_FIRST_COPY: &str = "    <assemble_item object_id=\"3\" instance_id=\"1\"/>\n";
const ASSEMBLE_SECOND: &str = "    <assemble_item object_id=\"5\" instance_id=\"0\"/>\n";

#[test]
fn compares_complete_model_settings_objects_without_ordering_them() {
    let assembly = assemble(&[ASSEMBLE_FIRST, ASSEMBLE_FIRST_COPY, ASSEMBLE_SECOND]);
    let swapped_assembly = assemble(&[ASSEMBLE_SECOND, ASSEMBLE_FIRST, ASSEMBLE_FIRST_COPY]);
    let reference = config(&[FIRST, SECOND, PLATE_A, PLATE_B, &assembly]);
    let swapped = config(&[SECOND, FIRST, PLATE_A, PLATE_B, &swapped_assembly]);
    let temp = temp_dir();
    assert!(compare(temp.path(), &[(&reference, ""), (&swapped, "")]));
}

#[test]
fn rejects_changes_to_model_settings_object_bytes_or_membership() {
    let changed = FIRST.replace("part id=\"1\"", "part id=\"9\"");
    let two = config(&[FIRST, SECOND, PLATE_A, PLATE_B]);
    let one = config(&[FIRST, PLATE_A, PLATE_B]);
    let zero = config(&[PLATE_A, PLATE_B]);
    let temp = temp_dir();
    for unchanged in [&zero, &one] {
        assert!(compare(temp.path(), &[(unchanged, ""), (unchanged, "")]));
    }
    for (left, right, other) in [
        (&two, &config(&[SECOND, &changed, PLATE_A, PLATE_B]), ""),
        (&two, &one, ""),
        (&one, &zero, ""),
        (&two, &one, SECOND),
    ] {
        assert!(!compare(temp.path(), &[(left, ""), (right, other)]));
    }
}

#[test]
fn keeps_model_settings_structure_and_other_members_ordered() {
    let assembly = assemble(&[ASSEMBLE_FIRST, ASSEMBLE_FIRST_COPY, ASSEMBLE_SECOND]);
    let swapped_assembly = assemble(&[ASSEMBLE_SECOND, ASSEMBLE_FIRST, ASSEMBLE_FIRST_COPY]);
    let reordered_instances = assemble(&[ASSEMBLE_SECOND, ASSEMBLE_FIRST_COPY, ASSEMBLE_FIRST]);
    let split_object = assemble(&[ASSEMBLE_FIRST, ASSEMBLE_SECOND, ASSEMBLE_FIRST_COPY]);
    let extra_blank = assemble(&[ASSEMBLE_SECOND, "\n", ASSEMBLE_FIRST, ASSEMBLE_FIRST_COPY]);
    let reference = config(&[FIRST, SECOND, PLATE_A, PLATE_B, &assembly]);
    let objects = config(&[FIRST, SECOND]);
    let swapped_objects = config(&[SECOND, FIRST]);
    let temp = temp_dir();
    for changed in [
        config(&[SECOND, FIRST, PLATE_B, PLATE_A, &swapped_assembly]),
        config(&[SECOND, PLATE_A, FIRST, PLATE_B, &swapped_assembly]),
        config(&[SECOND, FIRST, PLATE_A, PLATE_B, &assembly]),
        config(&[FIRST, SECOND, PLATE_A, PLATE_B, &swapped_assembly]),
        config(&[SECOND, FIRST, PLATE_A, PLATE_B, &reordered_instances]),
        config(&[FIRST, SECOND, PLATE_A, PLATE_B, &split_object]),
        config(&[SECOND, FIRST, PLATE_A, PLATE_B, &extra_blank]),
        config(&[SECOND, "\n", FIRST, PLATE_A, PLATE_B, &swapped_assembly]),
    ] {
        assert!(!compare(temp.path(), &[(&reference, ""), (&changed, "")]));
    }
    assert!(!compare(
        temp.path(),
        &[(&reference, &objects), (&reference, &swapped_objects)],
    ));
}

const MODEL: &str = "3D/3dmodel.model";
const OBJECT_A: &str = "3D/Objects/a_1.model";
const OBJECT_B: &str = "3D/Objects/b_2.model";

#[test]
fn compares_object_models_as_one_unordered_span() {
    let reference = [
        (MODEL, "m"),
        (OBJECT_A, "a"),
        (OBJECT_B, "b"),
        (SETTINGS, ""),
    ];
    let swapped = [
        (MODEL, "m"),
        (OBJECT_B, "b"),
        (OBJECT_A, "a"),
        (SETTINGS, ""),
    ];
    let temp = temp_dir();
    assert!(compare_archives(temp.path(), [&reference, &swapped]));
    for changed in [
        [
            (MODEL, "m"),
            (OBJECT_B, "b"),
            (SETTINGS, ""),
            (OBJECT_A, "a"),
        ],
        [
            (OBJECT_B, "b"),
            (OBJECT_A, "a"),
            (MODEL, "m"),
            (SETTINGS, ""),
        ],
        [
            (MODEL, "m"),
            (OBJECT_A, "a"),
            ("3D/Objects/c_2.model", "b"),
            (SETTINGS, ""),
        ],
        [
            (MODEL, "m"),
            (OBJECT_B, "a"),
            (OBJECT_A, "b"),
            (SETTINGS, ""),
        ],
    ] {
        assert!(!compare_archives(temp.path(), [&reference, &changed]));
    }
}

fn assemble(items: &[&str]) -> String {
    format!("  <assemble>\n{}  </assemble>\n", items.concat())
}

fn config(children: &[&str]) -> String {
    format!("<config>\n{}</config>\n", children.concat())
}

fn temp_dir() -> tempfile::TempDir {
    tempfile::tempdir_in(crate::artifacts::root_from_env().unwrap()).unwrap()
}

fn compare(root: &Path, archives: &[(&str, &str); 2]) -> bool {
    let [native, ares] = archives.map(|(settings, other)| [(SETTINGS, settings), (OTHER, other)]);
    compare_archives(root, [&native, &ares])
}

fn compare_archives(root: &Path, archives: [&[(&str, &str)]; 2]) -> bool {
    let [reference, actual] = ["native.3mf", "ares.3mf"].map(|name| root.join(name));
    for (path, members) in [&reference, &actual].into_iter().zip(archives) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in members {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    let expected = archive_members(&reference);
    let actual_members = archive_members(&actual);
    catch_unwind(|| compare_archive_members(&expected, &actual_members, &actual)).is_ok()
}
