//! Native placement notice texts (`GLCanvas3D.cpp:1911-2028`).

use crate::options::format_number;

pub(super) fn object_clashed(names: &[String]) -> String {
    let mut text =
        "Following objects are laid over the boundary of plate or exceeds the height limit:\n"
            .to_owned();
    for name in names {
        text.push_str(name);
        text.push('\n');
    }
    text.push_str(
        "Please solve the problem by moving it totally on or off the plate, and confirming that the height is within the build volume.\n",
    );
    text
}

pub(super) fn extruder_limits(area: &[[f64; 4]; 2], heights: [f64; 2]) -> (String, String) {
    let limits = |name: &str, values: [f64; 4], height: f64| {
        format!(
            "{name}: X:{}-{}, Y:{}-{}, Z:{}-{}",
            format_number(values[0]),
            format_number(values[1]),
            format_number(values[2]),
            format_number(values[3]),
            format_number(0.0),
            format_number(height),
        )
    };
    (
        limits("Left nozzle", area[0], heights[0]),
        limits("Right nozzle", area[1], heights[1]),
    )
}

pub(super) fn extruder_unprintable(names: &[String], right: bool, limits: &str) -> String {
    let nozzle = if right { "right nozzle" } else { "left nozzle" };
    let prefix = if names.len() > 1 {
        format!("The position or size of some models exceeds the {nozzle}'s printable range.")
    } else {
        format!(
            "The position or size of the model {} exceeds the {nozzle}'s printable range.",
            names.first().map_or("", String::as_str)
        )
    };
    if right {
        format!(
            "{prefix} Please check and adjust the part's position or size to fit the printable range:\n{limits}"
        )
    } else {
        format!(
            "{prefix} Please check and adjust the part's position or size to fit the printable range:\n{limits}\n"
        )
    }
}

pub(super) const EXTRUDER_FALLBACK: &str = "The position or size of some models exceeds the assigned extruder's printable range. Please check and adjust the part's position or size to fit the printable range.";

pub(super) const IMEX_OBJECT: &str = "Cannot slice: an object overlaps an area reserved for IDEX/IQEX parallel printing (a secondary zone, or a carriage clearance strip inside the primary zone).";
pub(super) const IMEX_TOWER: &str = "Cannot slice: the prime tower overlaps an area reserved for IDEX/IQEX parallel printing (a secondary zone, or a carriage clearance strip inside the primary zone).";
