//! Printer bed asset slots and extension rule shared by bundle export and
//! import (`k_bed_asset_slots`, `bed_asset_extension`).

pub(super) const SLOTS: [(&str, &str); 2] = [
    ("bed_custom_texture", "texture"),
    ("bed_custom_model", "model"),
];

pub(super) fn bed_asset_extension<'a>(value: &'a str, option: &str) -> Option<&'a str> {
    let base = value.rfind(['/', '\\']).map_or(0, |slash| slash + 1);
    let dot = value.rfind('.')?;
    if dot < base || dot + 1 >= value.len() {
        return None;
    }
    let ext = &value[dot..];
    let allowed = if option == "bed_custom_texture" {
        ext.eq_ignore_ascii_case(".png") || ext.eq_ignore_ascii_case(".svg")
    } else {
        ext.eq_ignore_ascii_case(".stl")
    };
    allowed.then_some(ext)
}
