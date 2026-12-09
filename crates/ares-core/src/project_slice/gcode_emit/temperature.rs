//! `GCodeWriter::set_temperature` command formatting (`117–165`).

use crate::{GCodeFlavor, PrinterGCodeSourceOptions};

pub(super) fn append(
    output: &mut Vec<u8>,
    flavor: GCodeFlavor,
    temperature: u32,
    wait: bool,
    tool: Option<usize>,
) {
    output.extend_from_slice(command(flavor, temperature, wait, tool, "").as_bytes());
}

// IMEXHelpers.cpp:88–95: an out-of-range or non-IMEX logical ID passes through.
pub(super) fn physical_heater_for(printer: &PrinterGCodeSourceOptions, logical: usize) -> i64 {
    if printer.is_imex.0
        && let Some(head) = printer.physical_extruder_map.0.get(logical)
    {
        return i64::from(head.0);
    }
    logical as i64
}

// GCodeWriter.cpp:359–372 maps the address before formatting the command.
pub(super) fn append_logical(
    output: &mut Vec<u8>,
    printer: &PrinterGCodeSourceOptions,
    temperature: u32,
    wait: bool,
    tool: Option<usize>,
) {
    let address = tool
        .map(|logical| physical_heater_for(printer, logical))
        .filter(|&head| head != -1);
    output.extend_from_slice(
        command(printer.gcode_flavor, temperature, wait, address, "").as_bytes(),
    );
}

pub(super) fn command(
    flavor: GCodeFlavor,
    temperature: u32,
    wait: bool,
    tool: Option<impl std::fmt::Display>,
    comment: &str,
) -> String {
    if wait && flavor.skips_waiting_nozzle_temperature() {
        return String::new();
    }
    let command = flavor.nozzle_temperature_code(wait);
    let parameter = if matches!(flavor, GCodeFlavor::Mach3 | GCodeFlavor::Machinekit) {
        'P'
    } else {
        'S'
    };
    let tool = match (flavor, tool) {
        (_, None) => String::new(),
        (GCodeFlavor::RepRapFirmware, Some(tool)) => format!(" P{tool}"),
        (_, Some(tool)) => format!(" T{tool}"),
    };
    let comment = if !comment.is_empty() {
        comment
    } else if command == "M109" {
        "set nozzle temperature and wait for it to be reached"
    } else {
        "set nozzle temperature"
    };
    let mut output = format!("{command} {parameter}{temperature}{tool} ; {comment}\n");
    if flavor.waits_after_nozzle_temperature(wait) {
        output.push_str("M116 ; wait for temperature to be reached\n");
    }
    output
}
