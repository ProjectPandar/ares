use super::{GCODE, comparator, resaved};

fn records<'a>(members: &'a [comparator::Member], file: &str, prefix: &str) -> Vec<&'a str> {
    let member = members.iter().find(|entry| entry.name == file).unwrap();
    std::str::from_utf8(&member.bytes)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with(prefix))
        .collect()
}

fn compare(fixture: &str) {
    resaved::compare_archives(fixture, &["--slice", "1"], |mut native, mut ares| {
        let info = "Metadata/slice_info.config";
        let objects = records(&native, info, "    <object ");
        assert_eq!(objects.len(), 2);
        assert_eq!(objects, records(&ares, info, "    <object "));
        let exclude = "EXCLUDE_OBJECT_DEFINE ";
        assert_eq!(
            records(&native, GCODE, exclude),
            records(&ares, GCODE, exclude)
        );
        for entries in [&mut native, &mut ares] {
            entries.retain(|entry| {
                entry.name.starts_with("3D/")
                    || matches!(
                        entry.name.as_str(),
                        "_rels/.rels" | "Metadata/model_settings.config" | "Metadata/plate_1.json"
                    )
            });
        }
        comparator::compare_members(native, ares);
    });
}

#[test]
fn unprintable_first_object_has_no_print_footprint() {
    compare("planar-cut/printable-auto-drop-unprintable-first.3mf");
}

#[test]
fn rotated_copies_keep_the_same_plate_object_index() {
    compare("saved-affine-instances/rotated-duplicate.3mf");
}

#[test]
fn unprintable_first_copy_keeps_its_plate_index() {
    compare("print-object-centering/nonprintable-first.3mf");
}

#[test]
fn unprintable_mesh_owner_keeps_its_plate_record() {
    compare("shared-mesh-centering/unassigned-owner.3mf");
}
