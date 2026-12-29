use std::collections::BTreeMap;

use ares_core::{
    ObjectTableColumn, ObjectTableOutcome, ObjectTablePasteInput, ObjectTablePastePlan,
    ObjectTableRow, ObjectTableRowRef, PlaterSession,
};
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
pub(super) const OUTER_WALL_OBJECT: &[u8] =
    include_bytes!("../../../../tests/parity/object-table/outer_wall180_object_255.3mf");
pub(super) const OUTER_WALL_PART: &[u8] =
    include_bytes!("../../../../tests/parity/object-table/outer_wall180_part_255.3mf");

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

/// Applies a grid/rule edit the way the dialog's rule writer does (`op: "apply"`).
pub(super) fn apply_edit(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    key: &str,
    value: Option<serde_json::Value>,
) -> Result<ObjectTableOutcome, ares_core::SliceError> {
    let category = ObjectTableColumn::from_key(key).map_or("All", ObjectTableColumn::category);
    let mut edit = serde_json::json!({ "key": key });
    if let Some(value) = value {
        edit["value"] = value;
    }
    let request = serde_json::json!({
        "op": "apply",
        "object": row.object,
        "volume": row.volume,
        "category": category,
        "edits": [edit],
    });
    session.object_table_request(&request.to_string())
}

/// Edits a non-config cell the way the dialog's direct `op: "cell"` path does.
pub(super) fn cell_edit(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    column: ObjectTableColumn,
    value: Option<serde_json::Value>,
) -> bool {
    let request = serde_json::json!({
        "op": "cell",
        "object": row.object,
        "volume": row.volume,
        "column": column.key(),
        "value": value,
    });
    session
        .object_table_request(&request.to_string())
        .unwrap()
        .changed
        > 0
}

pub(super) fn paste_plan(
    session: &PlaterSession,
    input: &ObjectTablePasteInput<'_>,
) -> Result<ObjectTablePastePlan, ares_core::SliceError> {
    session.object_table_paste_plan(input)
}
