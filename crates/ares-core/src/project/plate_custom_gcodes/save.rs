//! Writing `Metadata/custom_gcode_per_layer.xml`
//! (`_add_custom_gcode_per_print_z_file_to_archive`, `bbs_3mf.cpp:9079-9132`).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::gcode_processor::CustomGCodeType;

use super::{CUSTOM_GCODE_PER_PRINT_Z_FILE, CustomGCodeInfo, CustomGCodeMode};

/// The config strings a tick's `gcode` attribute takes (`:9101-9105`).
pub(crate) struct TickGCodes<'a> {
    pub(crate) pause: &'a str,
    pub(crate) template: &'a str,
}

/// The file for every plate entry, or none when there is no entry at all
/// (`has_custom_gcode`, `:9081-9118`); an entry left with no tick still writes
/// its plate. `pt::write_xml` puts the whole tree on one line after the
/// declaration, and `boost::replace_all(out, "><", ">\n<")` (`:9124`) breaks it
/// between the elements, with no trailing newline.
pub(crate) fn write(
    plates: &BTreeMap<i32, CustomGCodeInfo>,
    gcodes: &TickGCodes<'_>,
) -> Option<(String, Vec<u8>)> {
    if plates.is_empty() {
        return None;
    }
    let mut out =
        String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<custom_gcodes_per_layer>\n");
    for (index, info) in plates {
        writeln!(out, "<plate>\n<plate_info id=\"{}\"/>", index + 1).unwrap();
        for item in &info.gcodes {
            // `pt::ptree::put<double>` streams at `double::max_digits10`.
            let top_z = crate::options::format_number_precision(item.print_z, 17);
            let kind = type_number(item.kind);
            let gcode = match item.kind {
                CustomGCodeType::PausePrint => gcodes.pause,
                CustomGCodeType::Template => gcodes.template,
                CustomGCodeType::ToolChange => "tool_change",
                _ => &item.extra,
            };
            let (color, extra, gcode) = (escape(&item.color), escape(&item.extra), escape(gcode));
            writeln!(
                out,
                "<layer top_z=\"{top_z}\" type=\"{kind}\" extruder=\"{}\" color=\"{color}\" extra=\"{extra}\" gcode=\"{gcode}\"/>",
                item.extruder,
            )
            .unwrap();
        }
        writeln!(out, "<mode value=\"{}\"/>\n</plate>", mode_name(info.mode)).unwrap();
    }
    out.push_str("</custom_gcodes_per_layer>");
    Some((CUSTOM_GCODE_PER_PRINT_Z_FILE.to_owned(), out.into_bytes()))
}

/// `CustomGCode::Type` as its integer (`CustomGCode.hpp:14-22`).
fn type_number(kind: CustomGCodeType) -> u8 {
    match kind {
        CustomGCodeType::ColorChange => 0,
        CustomGCodeType::PausePrint => 1,
        CustomGCodeType::ToolChange => 2,
        CustomGCodeType::Template => 3,
        CustomGCodeType::Custom => 4,
        CustomGCodeType::Unknown => 5,
    }
}

/// `CustomGCode.hpp:64-66`: any other mode is written as MultiExtruder
/// (`:9108-9111`).
fn mode_name(mode: CustomGCodeMode) -> &'static str {
    match mode {
        CustomGCodeMode::SingleExtruder => "SingleExtruder",
        CustomGCodeMode::MultiAsSingle => "MultiAsSingle",
        CustomGCodeMode::Undef | CustomGCodeMode::MultiExtruder => "MultiExtruder",
    }
}

/// `encode_char_entities` (boost's `xml_parser_write.hpp`), which escapes the
/// same five characters in an attribute value.
fn escape(value: &str) -> std::borrow::Cow<'_, str> {
    quick_xml::escape::escape(value)
}
