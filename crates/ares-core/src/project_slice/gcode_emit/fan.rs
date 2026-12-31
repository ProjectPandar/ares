//! `GCodeWriter::set_fan` (`GCodeWriter.cpp:1561-1597`).

use crate::GCodeFlavor;

pub(in crate::project_slice::gcode_emit) fn command(
    flavor: GCodeFlavor,
    speed: u32,
    gcode_comments: bool,
    part_cooling_fan_min_pwm: u32,
) -> String {
    let speed = if speed > 0 && part_cooling_fan_min_pwm > 0 && speed < part_cooling_fan_min_pwm {
        part_cooling_fan_min_pwm
    } else {
        speed
    };
    let (code, comment) = if speed == 0 {
        let code = match flavor {
            GCodeFlavor::Teacup => "M106 S0",
            GCodeFlavor::MakerWare | GCodeFlavor::Sailfish => "M127",
            _ => "M106 S0",
        };
        (
            code.to_owned(),
            if gcode_comments { " ; disable fan" } else { "" },
        )
    } else {
        let code = match flavor {
            GCodeFlavor::MakerWare | GCodeFlavor::Sailfish => "M126".to_owned(),
            GCodeFlavor::Mach3 | GCodeFlavor::Machinekit => {
                format!("M106 P{}", fan_pwm(speed))
            }
            _ => format!("M106 S{}", fan_pwm(speed)),
        };
        (code, if gcode_comments { " ; enable fan" } else { "" })
    };
    format!("{code}{comment}\n")
}

fn fan_pwm(speed: u32) -> u32 {
    (255.5 * f64::from(speed) / 100.0).floor() as u32
}

pub(in crate::project_slice::gcode_emit) fn append_off(
    output: &mut Vec<u8>,
    flavor: GCodeFlavor,
    gcode_comments: bool,
    part_cooling_fan_min_pwm: u32,
    auxiliary_fan: bool,
) {
    output
        .extend_from_slice(command(flavor, 0, gcode_comments, part_cooling_fan_min_pwm).as_bytes());
    if auxiliary_fan {
        let comment = if gcode_comments {
            " ; disable additional fan "
        } else {
            ""
        };
        output.extend_from_slice(format!("M106 P2 S0{comment}\n").as_bytes());
    }
}
