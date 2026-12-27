use crate::options::GCodeFlavor;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProcessorLimits {
    pub(crate) print_acceleration: f64,
    pub(crate) retract_acceleration: f64,
    pub(crate) travel_acceleration: f64,
    pub(crate) gcode_flavor: GCodeFlavor,
    pub(crate) bbl_printer: bool,
    pub(crate) junction_deviation: f64,
    pub(crate) min_extruding_rate: f64,
    pub(crate) min_travel_rate: f64,
    pub(crate) jerk: [f64; 4],
    pub(crate) plate_index: u32,
}
