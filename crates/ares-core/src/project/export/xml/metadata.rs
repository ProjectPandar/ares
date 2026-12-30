use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write;

use quick_xml::escape::escape;

use super::super::BAMBU_VERSION;
use crate::ORCA_SLICER_COMPATIBILITY_VERSION as ORCA_VERSION;

/// The root model's metadata (`_add_model_file_to_archive`, bbs_3mf.cpp:7224-7314): the opened
/// file's items with the design, date and slicer keys overwritten, written in key order with a
/// fresh `OrcaSlicer` line after `Application`. The design keys are escaped when set and again
/// when written. Cover thumbnail targets join the same key order, so they land before `Title`
/// exactly as the archive writer emits its metadata map.
pub(super) fn write(
    out: &mut String,
    loaded: &BTreeMap<String, String>,
    metadata: &[(String, String)],
    cover_targets: &[Option<String>; 2],
    minimal_published: bool,
) {
    let loaded_value = |name: &str| loaded.get(name).map_or("", String::as_str);
    let mut items: BTreeMap<&str, Cow<'_, str>> = loaded
        .iter()
        .map(|(name, value)| (name.as_str(), Cow::Borrowed(value.as_str())))
        .collect();
    // _handle_end_metadata reads both spellings into `copyright` (bbs_3mf.cpp:4224-4229).
    let copyright = loaded
        .get("Copyright")
        .or_else(|| loaded.get("CopyRight"))
        .map_or("", String::as_str);
    for (name, value) in [
        ("Title", loaded_value("Title")),
        ("Origin", loaded_value("Origin")),
        ("Designer", loaded_value("Designer")),
        ("DesignerCover", loaded_value("DesignerCover")),
        ("Description", loaded_value("Description")),
        ("Copyright", copyright),
        ("License", loaded_value("License")),
    ] {
        items.insert(name, escape(value));
    }
    if !loaded_value("model_id").is_empty() {
        items.insert("Region", Cow::Borrowed(loaded_value("Region")));
    }
    for name in ["DesignerUserId", "CreationDate", "ModificationDate"] {
        items.insert(name, Cow::Borrowed(""));
    }
    for (key, target) in ["Thumbnail_Middle", "Thumbnail_Small"]
        .into_iter()
        .zip(cover_targets.iter())
    {
        if let Some(target) = target {
            items.insert(key, Cow::Owned(target.clone()));
        }
    }
    for (name, value) in metadata {
        items.insert(name.as_str(), Cow::Owned(escape(value).into_owned()));
    }
    if minimal_published {
        for name in [
            "Application",
            "OrcaSlicer",
            "BambuStudio:3mfVersion",
            "bamboo_slicer:Version3mf",
        ] {
            items.remove(name);
        }
    } else {
        items.insert(
            "Application",
            Cow::Owned(format!("BambuStudio-{BAMBU_VERSION}")),
        );
        items.insert("BambuStudio:3mfVersion", Cow::Borrowed("1"));
    }
    for (name, value) in items {
        let value = escape(value.as_ref());
        writeln!(out, " <metadata name=\"{name}\">{value}</metadata>").unwrap();
        if name == "Application" && !minimal_published {
            writeln!(
                out,
                " <metadata name=\"OrcaSlicer\">{ORCA_VERSION}</metadata>"
            )
            .unwrap();
        }
    }
}
