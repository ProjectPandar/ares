use std::collections::BTreeMap;

use ares_core::{ObjectTableRow, ObjectTableRowRef};
use regex::Regex;

pub(super) const X1C: &[u8] =
    include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/x1c-adaptive.3mf");
pub(super) const SEAM: &[u8] =
    include_bytes!("../../../../tests/parity/coints-comma-regression/seam-variant.3mf");
pub(super) const PRINTABLE_WALL5: &[u8] =
    include_bytes!("../../../../tests/parity/object-table/printable_wall5_255.3mf");
pub(super) const PART_WALL5: &[u8] =
    include_bytes!("../../../../tests/parity/object-table/part_wall5_255.3mf");
pub(super) const TWO_FIL: &[u8] =
    include_bytes!("../../../../tests/parity/additional-fan-height-ranges/above.3mf");
pub(super) const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../../tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf");

pub(super) fn entry(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut file = archive.by_name(name).unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string(&mut file, &mut text).unwrap();
    text
}

pub(super) fn metadata(block: &str) -> BTreeMap<String, String> {
    let re = Regex::new(r#"<metadata key="([^"]*)" value="([^"]*)""#).unwrap();
    re.captures_iter(block)
        .map(|capture| (capture[1].to_owned(), capture[2].to_owned()))
        .collect()
}

type SavedObject = (
    BTreeMap<String, String>,
    BTreeMap<String, BTreeMap<String, String>>,
);

pub(super) fn saved_objects(bytes: &[u8]) -> BTreeMap<String, SavedObject> {
    let xml = entry(bytes, "Metadata/model_settings.config");
    let object_re = Regex::new(r#"(?s)<object id="([^"]+)"[^>]*>(.*?)</object>"#).unwrap();
    let part_re = Regex::new(r#"(?s)<part id="([^"]+)"[^>]*>(.*?)</part>"#).unwrap();
    object_re
        .captures_iter(&xml)
        .map(|capture| {
            let body = &capture[2];
            let parts = part_re
                .captures_iter(body)
                .map(|part| (part[1].to_owned(), metadata(&part[2])))
                .collect();
            let object_body = part_re.replace_all(body, "");
            (capture[1].to_owned(), (metadata(&object_body), parts))
        })
        .collect()
}

pub(super) fn saved_printable(bytes: &[u8]) -> Vec<String> {
    let xml = entry(bytes, "3D/3dmodel.model");
    let re = Regex::new(r#"<item [^>]*printable="([^"]+)""#).unwrap();
    re.captures_iter(&xml)
        .map(|capture| capture[1].to_owned())
        .collect()
}

pub(super) fn row_ref(row: &ObjectTableRow) -> ObjectTableRowRef {
    ObjectTableRowRef {
        object: row.object,
        volume: row.volume,
    }
}
