use std::fmt::Write;

use crate::{CustomGCodeMode, Project, gcode_processor::CustomGCodeType};

pub(super) type CustomGCodePlates = std::collections::BTreeMap<i32, crate::CustomGCodeInfo>;

pub(super) fn archive_inputs(project: &Project) -> (CustomGCodePlates, String, String) {
    let gcode = &project.settings().printer.gcode;
    (
        project.plates_custom_gcodes().clone(),
        gcode.machine_pause_gcode.0.clone(),
        gcode.template_custom_gcode.0.clone(),
    )
}

pub(super) fn write_for_archive(
    plates: &CustomGCodePlates,
    (fallback_pause, fallback_template): (&str, &str),
    archive: Option<&crate::SlicedArchive>,
) -> Option<Vec<u8>> {
    let settings = archive.and_then(|archive| {
        crate::project::raw_settings::ProjectSettingsRaw::from_embedded_json(
            &archive.project_settings,
        )
        .ok()
        .map(|(raw, _)| raw)
    });
    write_plates(
        plates,
        (fallback_pause, fallback_template),
        settings.as_ref(),
    )
}

pub(super) fn write(project: &Project) -> Option<Vec<u8>> {
    let printer = &project.settings().printer.gcode;
    write_plates(
        project.plates_custom_gcodes(),
        (
            printer.machine_pause_gcode.0.as_str(),
            printer.template_custom_gcode.0.as_str(),
        ),
        None,
    )
}

pub(super) fn write_plates(
    plates: &CustomGCodePlates,
    (fallback_pause, fallback_template): (&str, &str),
    settings: Option<&crate::project::raw_settings::ProjectSettingsRaw>,
) -> Option<Vec<u8>> {
    if plates.is_empty() {
        return None;
    }
    let mut out =
        String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<custom_gcodes_per_layer>\n");
    // bbs_3mf.cpp:9079–9127 includes the effective script for each event.
    for (index, info) in plates {
        writeln!(out, "<plate>\n<plate_info id=\"{}\"/>", index + 1).unwrap();
        for item in &info.gcodes {
            let raw_script = |key: &str| {
                settings
                    .and_then(|settings| settings.get(key))
                    .and_then(crate::project::raw_settings::RawConfigValue::token)
            };
            let pause = raw_script("machine_pause_gcode");
            let template = raw_script("template_custom_gcode");
            let gcode = match item.kind {
                CustomGCodeType::PausePrint => pause.as_deref().unwrap_or(fallback_pause),
                CustomGCodeType::Template => template.as_deref().unwrap_or(fallback_template),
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
