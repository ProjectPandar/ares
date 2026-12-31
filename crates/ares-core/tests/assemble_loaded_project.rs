//! `Plater.cpp:10075,10417-10424`: opened projects initialize assemble transforms from instances.

use std::io::Read;

use ares_core::{ConfigOverrides, PlaterSession};

const OPENED: &[u8] =
    include_bytes!("../../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf");
const WITH_ASSEMBLE: &[u8] = include_bytes!(
    "../../../tests/parity/filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf"
);

fn saved_model_settings(session: &PlaterSession) -> String {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn transforms(xml: &str) -> Vec<String> {
    xml.split("<assemble_item ")
        .skip(1)
        .map(|item| {
            let transform = item.split("transform=\"").nth(1).unwrap();
            transform.split('"').next().unwrap().to_string()
        })
        .collect()
}

#[test]
fn opened_project_initializes_assemble_transforms_from_instances() {
    // Original window `saved.3mf`: object_id 6 (145 128 2.5) then object_id 4 (115 128 0).
    let xml = saved_model_settings(&PlaterSession::load(OPENED.to_vec()).unwrap());
    let mut items: Vec<(String, String)> = xml
        .split("<assemble_item ")
        .skip(1)
        .map(|item| {
            let id = item.split("object_id=\"").nth(1).unwrap();
            let id = id.split('"').next().unwrap().to_string();
            let transform = item.split("transform=\"").nth(1).unwrap();
            let transform = transform.split('"').next().unwrap().to_string();
            (id, transform)
        })
        .collect();
    items.sort();
    assert_eq!(
        items,
        vec![
            ("4".to_string(), "1 0 0 0 1 0 0 0 1 115 128 0".to_string()),
            ("6".to_string(), "1 0 0 0 1 0 0 0 1 145 128 2.5".to_string()),
        ]
    );
}

#[test]
fn project_with_assemble_items_keeps_them() {
    let before = {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(WITH_ASSEMBLE)).unwrap();
        let mut xml = String::new();
        archive
            .by_name("Metadata/model_settings.config")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        let mut values = transforms(&xml);
        values.sort();
        values
    };
    let mut after = transforms(&saved_model_settings(
        &PlaterSession::load(WITH_ASSEMBLE.to_vec()).unwrap(),
    ));
    after.sort();
    assert_eq!(after, before);
}
