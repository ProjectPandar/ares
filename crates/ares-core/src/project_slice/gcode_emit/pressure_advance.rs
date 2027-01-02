//! Fixed PA command consumer (`GCode.cpp:8048–8053`, `GCodeWriter.cpp:370–391`).

use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

pub(super) fn append(
    output: &mut Vec<u8>,
    state: &mut super::motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    filament: usize,
) {
    append_filament(output, state, traversal, filament, None);
}

pub(super) fn append_selection(
    output: &mut Vec<u8>,
    state: &mut super::motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    filament: usize,
) {
    let map = &traversal
        .resolved
        .views
        .full
        .printer
        .gcode
        .physical_extruder_map
        .0;
    let head = state
        .template_context
        .imex_mode()
        .physical_head(map, filament);
    append_filament(output, state, traversal, filament, head);
}

pub(super) fn append_secondary_heads(
    output: &mut Vec<u8>,
    state: &mut super::motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    initial: usize,
) {
    let mode = state.template_context.imex_mode().clone();
    let settings = &traversal.resolved.views.full;
    let map = &settings.printer.gcode.physical_extruder_map.0;
    let initial_head = mode.physical_head(map, initial);
    let slots = settings.filament.gcode.filament_diameter.0.len();
    let is_bbl = super::tags::Tags::of(traversal).is_bbl();
    for &head in mode.active_heads() {
        if Some(head) == initial_head {
            continue;
        }
        if let Some(slot) = mode
            .filament_for_head(map, head)
            .filter(|&slot| slot < slots)
        {
            let fi =
                super::motion::tool_selection::active_filament_config_index(state, traversal, slot);
            if let Some(pa) = filament_pa(settings, fi) {
                output.extend_from_slice(
                    command(pa, settings.printer.gcode.gcode_flavor, is_bbl, Some(head)).as_bytes(),
                );
            }
        }
    }
}

fn append_filament(
    output: &mut Vec<u8>,
    state: &mut super::motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    filament: usize,
    head: Option<i32>,
) {
    let settings = &traversal.resolved.views.full;
    let is_bbl = super::tags::Tags::of(traversal).is_bbl();
    let fi =
        super::motion::tool_selection::active_filament_config_index(state, traversal, filament);
    if let Some(pa) = filament_pa(settings, fi) {
        state.adaptive_pa_resets.push((state.adaptive_pa_layer, pa));
        output.extend_from_slice(
            command(pa, settings.printer.gcode.gcode_flavor, is_bbl, head).as_bytes(),
        );
    }
}

fn filament_pa(settings: &crate::ProjectSettings, filament: usize) -> Option<f64> {
    let enabled = settings
        .filament
        .gcode
        .enable_pressure_advance
        .0
        .get(filament)
        .or_else(|| settings.filament.gcode.enable_pressure_advance.0.first())
        .is_some_and(|value| value.0);
    enabled.then(|| {
        settings
            .filament
            .gcode
            .pressure_advance
            .0
            .get(filament)
            .or_else(|| settings.filament.gcode.pressure_advance.0.first())
            .map_or(0.0, |value| value.0)
    })
}

pub(crate) fn command(
    pa: f64,
    flavor: crate::GCodeFlavor,
    is_bbl: bool,
    head: Option<i32>,
) -> String {
    if pa < 0.0 {
        return String::new();
    }
    let value = format_pa(pa);
    match flavor {
        _ if is_bbl => {
            format!("M900 K{value} L1000 M10 ; Override pressure advance value\n")
        }
        crate::GCodeFlavor::Klipper => {
            let extruder = match head {
                None => String::new(),
                Some(0) => " EXTRUDER=extruder".to_owned(),
                Some(head) => format!(" EXTRUDER=extruder{head}"),
            };
            format!(
                "SET_PRESSURE_ADVANCE ADVANCE={value}{extruder} ; Override pressure advance value\n"
            )
        }
        crate::GCodeFlavor::RepRapFirmware => {
            let head = head.unwrap_or(0);
            format!("M572 D{head} S{value}; Override pressure advance value\n")
        }
        crate::GCodeFlavor::MarlinFirmware if let Some(head) = head => {
            format!("M900 K{value} T{head}; Override pressure advance value\n")
        }
        crate::GCodeFlavor::Repetier => {
            format!("M233 X{value} Y{value} ; Override pressure advance value\n")
        }
        _ => format!("M900 K{value}; Override pressure advance value\n"),
    }
}

pub(crate) fn format_pa(value: f64) -> String {
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    if !value.is_finite() {
        return value.to_string().to_ascii_lowercase();
    }
    // defaultfloat chooses notation using the exponent after rounding.
    let scientific = format!("{value:.3e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific notation");
    let exponent: i32 = exponent.parse().expect("formatted exponent");
    if !(-4..4).contains(&exponent) {
        return format!(
            "{}e{exponent:+03}",
            mantissa.trim_end_matches('0').trim_end_matches('.')
        );
    }
    let decimals = (3 - exponent) as usize;
    let formatted = format!("{value:.decimals$}");
    if decimals == 0 {
        formatted
    } else {
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}
