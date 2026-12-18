//! Processor time-machine parity group: M73 progress placement
//! (`GCodeProcessor.cpp:748-754` cache, `:1241-1252` export probe) and the
//! estimated-printing-time placeholder tag suite. Registration split from
//! `runner.rs` at the 400-LOC module cap; test files are unchanged.

#[path = "../m73_progress_placement.rs"]
mod m73_progress_placement;

#[path = "../z_offset_extrusion_end.rs"]
mod z_offset_extrusion_end;

#[path = "g29_time.rs"]
mod g29_time;

#[path = "h2d_cross_head.rs"]
mod h2d_cross_head;

#[path = "placeholder.rs"]
mod placeholder;

#[path = "preheat_normal_move_durations.rs"]
mod preheat_normal_move_durations;

#[path = "type2_thermal_wait.rs"]
mod type2_thermal_wait;
