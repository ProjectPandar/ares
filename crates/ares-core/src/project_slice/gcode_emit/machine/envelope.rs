//! `GCode.cpp:5407-5491::print_machine_envelope`: limits over used extruders.

use crate::SliceError;
use crate::options::InputShaperType;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

pub(super) fn append_machine_envelope(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    used_filaments: &[usize],
) -> Result<(), SliceError> {
    let machine = &traversal.resolved.views.full.printer.machine;
    let filament_map = &traversal.resolved.views.runtime_gcode.filament_map.0;
    // All MAX_LIMIT keys here belong to printer_options_with_variant_2
    // (PrintConfig.cpp:10270-10287): normal/silent pairs per physical extruder.
    let max_limit = |values: &crate::OrcaFloats| {
        used_filaments
            .iter()
            .filter_map(|&filament| {
                let extruder = filament_map
                    .get(filament)
                    .map_or(0, |id| id.0.wrapping_sub(1));
                let slot = usize::try_from(extruder)
                    .ok()
                    .and_then(|id| id.checked_mul(2));
                // Legacy Hybrid inventory can omit a used head's pair.
                // Orca indexes past the vector in that case (GCode.cpp:5457).
                slot.and_then(|slot| values.0.get(slot))
                    .map(|value| value.0)
            })
            .reduce(f64::max)
            .ok_or_else(|| {
                SliceError::InvalidInput("no machine envelope limit for any used extruder".into())
            })
    };
    let flavor = traversal.resolved.views.full.printer.gcode.gcode_flavor;
    let rrf = flavor == crate::GCodeFlavor::RepRapFirmware;
    let factor: f64 = if rrf { 60.0 } else { 1.0 };
    // Upstream converts the envelope integers with `int(value + 0.5)`
    // (`GCode.cpp:5437-5479`).
    let half_up = |value: f64| (value + 0.5).floor() as i64;
    output.extend_from_slice(
        format!(
            "M201 X{} Y{} Z{} E{}\n",
            half_up(max_limit(&machine.machine_max_acceleration_x)?),
            half_up(max_limit(&machine.machine_max_acceleration_y)?),
            half_up(max_limit(&machine.machine_max_acceleration_z)?),
            half_up(max_limit(&machine.machine_max_acceleration_e)?),
        )
        .as_bytes(),
    );
    output.extend_from_slice(
        format!(
            "M203 X{} Y{} Z{} E{}\n",
            half_up(max_limit(&machine.machine_max_speed_x)? * factor),
            half_up(max_limit(&machine.machine_max_speed_y)? * factor),
            half_up(max_limit(&machine.machine_max_speed_z)? * factor),
            half_up(max_limit(&machine.machine_max_speed_e)? * factor),
        )
        .as_bytes(),
    );
    // Legacy Marlin exports travel acceleration equal to printing
    // acceleration; other flavors use the travel value.
    let print_acceleration = max_limit(&machine.machine_max_acceleration_extruding)?;
    let travel_acceleration = if flavor == crate::GCodeFlavor::MarlinLegacy {
        print_acceleration
    } else {
        max_limit(&machine.machine_max_acceleration_travel)?
    };
    if rrf {
        output.extend_from_slice(
            format!(
                "M204 P{} T{} ; sets acceleration (P, T), mm/sec^2\n",
                half_up(print_acceleration),
                half_up(travel_acceleration),
            )
            .as_bytes(),
        );
    } else if flavor == crate::GCodeFlavor::MarlinFirmware {
        output.extend_from_slice(
            format!(
                "M204 P{} R{} T{} ; sets acceleration (P, T) and retract acceleration (R), mm/sec^2\n",
                half_up(print_acceleration),
                half_up(max_limit(&machine.machine_max_acceleration_retracting)?),
                half_up(travel_acceleration),
            )
            .as_bytes(),
        );
    } else {
        output.extend_from_slice(
            format!(
                "M204 P{} R{} T{}\n",
                half_up(print_acceleration),
                half_up(max_limit(&machine.machine_max_acceleration_retracting)?),
                half_up(travel_acceleration),
            )
            .as_bytes(),
        );
    }
    let [jerk_x, jerk_y, jerk_z, jerk_e] = [
        max_limit(&machine.machine_max_jerk_x)? * factor,
        max_limit(&machine.machine_max_jerk_y)? * factor,
        max_limit(&machine.machine_max_jerk_z)? * factor,
        max_limit(&machine.machine_max_jerk_e)? * factor,
    ];
    if rrf {
        output.extend_from_slice(
            format!(
                "M566 X{jerk_x:.2} Y{jerk_y:.2} Z{jerk_z:.2} E{jerk_e:.2} ; sets the jerk limits, mm/min\n",
            )
            .as_bytes(),
        );
    } else {
        output.extend_from_slice(
            format!(
                "M205 X{jerk_x:.2} Y{jerk_y:.2} Z{jerk_z:.2} E{jerk_e:.2} ; sets the jerk limits, mm/sec\n",
            )
            .as_bytes(),
        );
    }
    if flavor == crate::GCodeFlavor::MarlinFirmware
        && let junction_deviation = max_limit(&machine.machine_max_junction_deviation)?
        && junction_deviation > 0.0
    {
        let comment = if traversal.resolved.views.full.process.print.gcode_comments.0 {
            " ; Junction Deviation"
        } else {
            ""
        };
        output.extend_from_slice(format!("M205 J{junction_deviation:.3}{comment}\n").as_bytes());
    }

    // `GCode.cpp:3991-3998` — input-shaping override lines, inside the
    // same `emit_machine_limits_to_gcode` gate as the M201-M205 block,
    // skipped only for legacy Marlin. The X call carries the shaper type;
    // the Y call is skipped for RepRapFirmware and when the type is
    // `Disable`.
    if machine.input_shaping_emit.0 && flavor != crate::GCodeFlavor::MarlinLegacy {
        // `GCodeWriter.cpp:473-477`: the ` ; Override input shaping`
        // suffix is emitted only under `gcode_comments`
        // (`full_gcode_comment`).
        let comment = traversal.resolved.views.full.process.print.gcode_comments.0;
        // `GCodeWriter.cpp:395` — `float damp, float freq` params: values
        // narrow to f32 before the fixed-precision format.
        let x_damp = machine.input_shaping_damp_x.0 as f32;
        let x_freq = machine.input_shaping_freq_x.0 as f32;
        let disable = machine.input_shaping_type == InputShaperType::Disable;
        output.extend_from_slice(
            suffix_comment(
                set_input_shaping(flavor, 'X', x_damp, x_freq, machine.input_shaping_type),
                comment,
            )
            .as_bytes(),
        );
        if flavor != crate::GCodeFlavor::RepRapFirmware && !disable {
            // Upstream passes `type = ""` for the Y call — no
            // `SHAPER_TYPE`/`P"..."` params are emitted.
            output.extend_from_slice(
                suffix_comment(
                    set_input_shaping_y(
                        flavor,
                        machine.input_shaping_damp_y.0 as f32,
                        machine.input_shaping_freq_y.0 as f32,
                    ),
                    comment,
                )
                .as_bytes(),
            );
        }
    }
    Ok(())
}

fn set_input_shaping_y(flavor: crate::GCodeFlavor, damp: f32, freq: f32) -> String {
    let mut params = String::new();
    match flavor {
        crate::GCodeFlavor::Klipper => {
            if freq > 0.0 {
                params.push_str(&format!(" SHAPER_FREQ_Y={freq:.2}"));
            }
            if damp > 0.0 {
                params.push_str(&format!(" DAMPING_RATIO_Y={damp:.3}"));
            }
            if params.is_empty() {
                String::new()
            } else {
                format!("SET_INPUT_SHAPER{params}")
            }
        }
        crate::GCodeFlavor::MarlinFirmware => {
            params.push_str(" Y");
            if freq > 0.0 {
                params.push_str(&format!(" F{freq:.2}"));
            }
            if damp > 0.0 {
                params.push_str(&format!(" D{damp:.3}"));
            }
            format!("M593{params}")
        }
        _ => String::new(),
    }
}

/// `GCodeWriter::set_input_shaping` (`GCodeWriter.cpp:395-481`): one
/// `M593`/`SET_INPUT_SHAPER` line per flavor. The `full_gcode_comment`
/// suffix is only emitted when G-code comments are enabled
/// (`GCodeWriter.cpp:473-477`), which the smoke fixture leaves off.
/// `GCodeWriter::set_input_shaping` (`GCodeWriter.cpp:395-481`) for the
/// X axis / disable call: `Disable` zeroes freq/damp, switches to the
/// all-axis `A`, and resets the type — but `disable` stays set so the
/// `|| disable` guards still emit the zeroed params. `full_gcode_comment`
/// suffix (`GCodeWriter.cpp:473-477`) is omitted — the smoke fixture
/// leaves comments off.
fn suffix_comment(line: String, comment: bool) -> String {
    if line.is_empty() {
        return String::new();
    }
    if comment {
        format!("{line} ; Override input shaping\n")
    } else {
        format!("{line}\n")
    }
}

fn set_input_shaping(
    flavor: crate::GCodeFlavor,
    axis: char,
    damp: f32,
    freq: f32,
    shaper_type: InputShaperType,
) -> String {
    let disable = shaper_type == InputShaperType::Disable;
    let (axis, damp, freq, shaper_type) = if disable {
        ('A', 0.0, 0.0, InputShaperType::Default)
    } else {
        (axis, damp, freq, shaper_type)
    };
    let mut params = String::new();
    match flavor {
        crate::GCodeFlavor::Klipper => {
            if shaper_type != InputShaperType::Default {
                params.push_str(&format!(" SHAPER_TYPE={}", shaper_type.as_str()));
            }
            if axis != 'A' {
                if freq > 0.0 {
                    params.push_str(&format!(" SHAPER_FREQ_{axis}={freq:.2}"));
                }
                if damp > 0.0 {
                    params.push_str(&format!(" DAMPING_RATIO_{axis}={damp:.3}"));
                }
            } else {
                if freq > 0.0 || disable {
                    params.push_str(&format!(" SHAPER_FREQ_X={freq:.2} SHAPER_FREQ_Y={freq:.2}"));
                }
                if damp > 0.0 || disable {
                    params.push_str(&format!(
                        " DAMPING_RATIO_X={damp:.3} DAMPING_RATIO_Y={damp:.3}"
                    ));
                }
            }
            if params.is_empty() {
                String::new()
            } else {
                format!("SET_INPUT_SHAPER{params}")
            }
        }
        crate::GCodeFlavor::RepRapFirmware => {
            if shaper_type != InputShaperType::Default && shaper_type != InputShaperType::Daa {
                params.push_str(&format!(" P\"{}\"", shaper_type.as_str()));
            }
            if freq > 0.0 || disable {
                params.push_str(&format!(" F{freq:.2}"));
            }
            if damp > 0.0 || disable {
                params.push_str(&format!(" S{damp:.3}"));
            }
            if params.is_empty() {
                String::new()
            } else {
                format!("M593{params}")
            }
        }
        crate::GCodeFlavor::MarlinFirmware => {
            if axis != 'A' {
                params.push_str(&format!(" {axis}"));
            }
            if freq > 0.0 || disable {
                params.push_str(&format!(" F{freq:.2}"));
            }
            if damp > 0.0 || disable {
                params.push_str(&format!(" D{damp:.3}"));
            }
            if params.is_empty() {
                String::new()
            } else {
                format!("M593{params}")
            }
        }
        _ => String::new(),
    }
}

/// `GCodeWriter::set_input_shaping` (`GCodeWriter.cpp:643-712`) for the
/// calibration switch's string shaper type and its flavor errors.
pub(in crate::project_slice::gcode_emit) fn set_input_shaping_text(
    flavor: crate::GCodeFlavor,
    axis: char,
    damp: f32,
    freq: f32,
    shaper_type: &str,
) -> Result<String, SliceError> {
    let disable = shaper_type == "Disable";
    let (axis, damp, freq, shaper_type) = if disable {
        ('A', 0.0, 0.0, "Default")
    } else {
        if freq < 0.0 || damp < 0.0 || damp > 1.0 || !matches!(axis, 'X' | 'Y' | 'Z' | 'A') {
            return Err(SliceError::InvalidInput(format!(
                "Invalid input shaping parameters: axis={axis}, freq={freq}, damp={damp}"
            )));
        }
        (axis, damp, freq, shaper_type)
    };
    let mut params = String::new();
    match flavor {
        crate::GCodeFlavor::Klipper => {
            if !shaper_type.is_empty() && shaper_type != "Default" {
                params.push_str(&format!(" SHAPER_TYPE={shaper_type}"));
            }
            if axis != 'A' {
                if freq > 0.0 {
                    params.push_str(&format!(" SHAPER_FREQ_{axis}={freq:.2}"));
                }
                if damp > 0.0 {
                    params.push_str(&format!(" DAMPING_RATIO_{axis}={damp:.3}"));
                }
            } else {
                if freq > 0.0 || disable {
                    params.push_str(&format!(" SHAPER_FREQ_X={freq:.2} SHAPER_FREQ_Y={freq:.2}"));
                }
                if damp > 0.0 || disable {
                    params.push_str(&format!(
                        " DAMPING_RATIO_X={damp:.3} DAMPING_RATIO_Y={damp:.3}"
                    ));
                }
            }
            Ok(if params.is_empty() {
                String::new()
            } else {
                format!("SET_INPUT_SHAPER{params}")
            })
        }
        crate::GCodeFlavor::RepRapFirmware => {
            if !shaper_type.is_empty() && shaper_type != "Default" && shaper_type != "DAA" {
                params.push_str(&format!(" P\"{shaper_type}\""));
            }
            if freq > 0.0 || disable {
                params.push_str(&format!(" F{freq:.2}"));
            }
            if damp > 0.0 || disable {
                params.push_str(&format!(" S{damp:.3}"));
            }
            Ok(if params.is_empty() {
                String::new()
            } else {
                format!("M593{params}")
            })
        }
        crate::GCodeFlavor::MarlinFirmware => {
            if axis != 'A' {
                params.push_str(&format!(" {axis}"));
            }
            if freq > 0.0 || disable {
                params.push_str(&format!(" F{freq:.2}"));
            }
            if damp > 0.0 || disable {
                params.push_str(&format!(" D{damp:.3}"));
            }
            Ok(if params.is_empty() {
                String::new()
            } else {
                format!("M593{params}")
            })
        }
        crate::GCodeFlavor::MarlinLegacy => Err(SliceError::InvalidInput(
            "Input shaping is not supported by Marlin < 2.1.2.\nCheck your firmware version and update your G-code flavor to ´Marlin 2´.".to_owned(),
        )),
        _ => Err(SliceError::InvalidInput(
            "Input shaping is only supported by Klipper, RepRapFirmware and Marlin 2.".to_owned(),
        )),
    }
}
