//! GUI export of remapped per-plate custom G-codes (`PartPlate.cpp:7226-7252`,
//! `bbs_3mf.cpp:9079-9132`).

use std::fmt::Write as _;

use ares_core::{CustomGCodeInfo, PlaterSession};

/// `PartPlateList::remap_custom_gcodes` (`PartPlate.cpp:6800-6825,7226-7252`)
/// re-keys `Model::plates_custom_gcodes` by plate id when a plate is deleted;
/// the GUI export writes the remapped map (`bbs_3mf.cpp:9079-9132`).
pub(super) fn rewrite(session: &PlaterSession) -> Option<String> {
    let plates = session.project().plates_custom_gcodes();
    if plates.is_empty() {
        return None;
    }
    let mut out =
        String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<custom_gcodes_per_layer>\n");
    for (index, info) in plates {
        writeln!(out, "<plate>\n<plate_info id=\"{}\"/>", index + 1).unwrap();
        write_layers(&mut out, info);
        out.push_str("</plate>\n");
    }
    out.push_str("</custom_gcodes_per_layer>");
    Some(out)
}

fn write_layers(out: &mut String, info: &CustomGCodeInfo) {
    for item in &info.gcodes {
        writeln!(
            out,
            "<layer top_z=\"{:?}\" type=\"{}\" extruder=\"{}\" color=\"{}\" extra=\"{}\"/>",
            item.print_z,
            item.raw_kind,
            item.extruder,
            quick_xml::escape::escape(&item.color),
            quick_xml::escape::escape(&item.extra),
        )
        .unwrap();
    }
}
