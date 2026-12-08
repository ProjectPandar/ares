use std::fmt::Write;

use crate::{CustomGCodeMode, Project, gcode_processor::CustomGCodeType};

pub(super) fn write(project: &Project) -> Option<Vec<u8>> {
    let plates = project.plates_custom_gcodes();
    if plates.is_empty() {
        return None;
    }
    let mut out =
        String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<custom_gcodes_per_layer>\n");
    let printer = &project.settings().printer.gcode;
    // bbs_3mf.cpp:9079–9127 includes the effective script for each event.
    for (index, info) in plates {
        writeln!(out, "<plate>\n<plate_info id=\"{}\"/>", index + 1).unwrap();
        for item in &info.gcodes {
            let gcode = match item.kind {
                CustomGCodeType::PausePrint => &printer.machine_pause_gcode.0,
                CustomGCodeType::Template => &printer.template_custom_gcode.0,
                CustomGCodeType::ToolChange => "tool_change",
                _ => &item.extra,
            };
            writeln!(out, "<layer top_z=\"{}\" type=\"{}\" extruder=\"{}\" color=\"{}\" extra=\"{}\" gcode=\"{}\"/>",
                crate::options::format_number_precision(item.print_z, 17), item.kind as u8,
                item.extruder, quick_xml::escape::escape(&item.color),
                quick_xml::escape::escape(&item.extra), quick_xml::escape::escape(gcode),
            ).unwrap();
        }
        let mode = match info.mode {
            CustomGCodeMode::SingleExtruder => "SingleExtruder",
            CustomGCodeMode::MultiAsSingle => "MultiAsSingle",
            _ => "MultiExtruder",
        };
        writeln!(out, "<mode value=\"{mode}\"/>\n</plate>").unwrap();
    }
    out.push_str("</custom_gcodes_per_layer>");
    Some(out.into_bytes())
}
