//! Appending pasted objects to the end of the model, as `Model::add_object` does.

use std::io::{Cursor, Read};

use ares_core::ConfigOverrides;

use super::*;

#[test]
fn pasted_objects_append_to_the_object_list_and_save_in_that_order() {
    // Copy object id 4 from one project; load another project where id 4 has another object
    // after it (a pasted copy has id 5), then paste the old clipboard. The new object must be
    // appended rather than inserted after the unrelated id 4.
    let source = load(TWO_OBJECTS);
    let mut clipboard = Clipboard::default();
    source.copy_objects(&[(1, 0)], &mut clipboard).unwrap();
    let mut target = load(TWO_OBJECTS);
    assert_eq!(
        target
            .project()
            .objects()
            .iter()
            .map(|object| object.id())
            .collect::<Vec<_>>(),
        vec![2, 4]
    );
    let mut other = Clipboard::default();
    target.copy_objects(&[(0, 0)], &mut other).unwrap();
    target.paste_objects(&other).unwrap();
    target.paste_objects(&clipboard).unwrap();
    target.paste_objects(&other).unwrap();
    target.paste_objects(&clipboard).unwrap();
    let ids = target
        .project()
        .objects()
        .iter()
        .map(|object| object.id())
        .collect::<Vec<_>>();
    assert_eq!(ids, vec![2, 4, 5, 6, 7, 8]);
    assert_eq!(target.project().models()[0].object_ids(), ids.as_slice());

    let saved = target.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(saved)).unwrap();
    let mut model = String::new();
    archive
        .by_name("3D/3dmodel.model")
        .unwrap()
        .read_to_string(&mut model)
        .unwrap();
    let resource_ids = xml_id_sequence(&model, "<object id=\"");
    let build_ids = xml_id_sequence(&model, "<item objectid=\"");
    assert_eq!(resource_ids, build_ids);
    assert_eq!(build_ids.len(), ids.len());
}

fn xml_id_sequence(xml: &str, marker: &str) -> Vec<u32> {
    xml.split(marker)
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap().parse::<u32>().unwrap())
        .collect()
}
