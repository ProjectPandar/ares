//! Basic information page (`Tab.cpp:6776-6852`).

use super::super::print_toggle::Toggle;

pub(super) fn run(t: &mut Toggle<'_>) {
    information(t);
    accessories(t);
}

fn information(t: &mut Toggle<'_>) {
    let is_bbl = t.facts.is_bbl_printer;
    let marlin_firmware = t.enum_is("gcode_flavor", "marlin2");
    let is_belt = t.boolean("belt_printer");
    let expert = matches!(
        t.facts.mode,
        crate::OptionMode::Expert | crate::OptionMode::Develop
    );
    for key in ["scan_first_layer", "bbl_use_printhost"] {
        t.line(
            key,
            is_bbl,
            -1,
            "This setting requires a Bambu Lab printer.",
        );
    }
    for key in [
        "use_firmware_retraction",
        "use_relative_e_distances",
        "support_multi_bed_types",
        "pellet_modded_printer",
        "bed_mesh_max",
        "bed_mesh_min",
        "bed_mesh_probe_distance",
        "adaptive_bed_mesh_margin",
        "thumbnails",
    ] {
        t.line(
            key,
            !is_bbl,
            -1,
            "This setting is unavailable for Bambu Lab printers.",
        );
    }
    t.line(
        "enable_power_loss_recovery",
        is_bbl || marlin_firmware,
        -1,
        "Power loss recovery requires a Bambu Lab printer or the Marlin firmware G-code flavor.",
    );
    let tilt_reason = "Build plate tilt is derived from the belt tilt on belt printers.";
    t.field("build_plate_tilt_x", !is_belt, -1, tilt_reason);
    t.field("build_plate_tilt_y", !is_belt, -1, tilt_reason);
    let belt_reason = "Enable belt printer mode to use this setting.";
    for key in [
        "belt_printer_infinite_y",
        "belt_slice_rotation_angle",
        "belt_slice_rotation",
        "gcode_remap_x",
        "gcode_remap_y",
        "gcode_remap_z",
    ] {
        t.line(key, is_belt, -1, belt_reason);
    }
    t.field(
        "belt_slice_rotation_angle",
        is_belt && !t.enum_is("belt_slice_rotation", "none"),
        -1,
        "Enable belt printer mode and select a belt rotation axis to edit its angle.",
    );
    t.line(
        "belt_frame_tilt_decouple",
        is_belt && expert,
        -1,
        "Enable belt printer mode and select Expert or Developer settings visibility to use this setting.",
    );
    t.line(
        "belt_frame_tilt_angle",
        is_belt && expert && t.boolean("belt_frame_tilt_decouple"),
        -1,
        "Enable belt printer mode, select Expert or Developer settings visibility, and decouple the machine frame tilt to edit its angle.",
    );
    t.line("belt_support_floor_offset", is_belt, -1, belt_reason);
}

fn accessories(t: &mut Toggle<'_>) {
    let support_parallel_printheads = t.boolean("support_parallel_printheads");
    let extruder_count = match t.config.option("nozzle_diameter") {
        crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Floats(
            values,
        ) => values.len().max(1),
        _ => 1,
    };
    let per_extruder = t.enum_is("bed_exclude_volume_mode", "per_extruder");
    let support_cooling_filter = t.boolean("support_cooling_filter");
    t.line(
        "parallel_printheads_count",
        support_parallel_printheads,
        -1,
        "Enable support for parallel printheads to edit their count.",
    );
    t.field("bed_exclude_area", true, -1, "");
    t.line(
        "bed_exclude_volume_mode",
        extruder_count > 1,
        -1,
        "Collision volume mode selection requires multiple extruders.",
    );
    t.line(
        "bed_exclude_volumes",
        extruder_count <= 1 || !per_extruder,
        -1,
        "Select a shared collision volume mode or use a single-extruder printer to edit this setting.",
    );
    t.line(
        "fan_direction",
        t.boolean("auxiliary_fan"),
        -1,
        "Enable the auxiliary fan to edit its direction.",
    );
    t.line(
        "support_air_filtration",
        !support_cooling_filter,
        -1,
        "Air filtration and the cooling filter are alternative accessories; disable cooling filter support to use air filtration.",
    );
    t.line(
        "cooling_filter_enabled",
        support_cooling_filter,
        -1,
        "Enable cooling filter support in the printer profile to use this setting.",
    );
}
