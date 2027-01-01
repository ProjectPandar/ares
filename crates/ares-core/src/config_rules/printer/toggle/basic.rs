use super::Toggle;

pub(super) fn run(t: &mut Toggle<'_>) {
    const BBL_ONLY: &str = "This setting requires a Bambu Lab printer.";
    const NOT_BBL: &str = "This setting is unavailable for Bambu Lab printers.";
    const BELT: &str = "Enable belt printer mode to use this setting.";
    let is_bbl = t.is_bbl();
    for key in [
        "scan_first_layer",
        "bbl_calib_mark_logo",
        "bbl_use_printhost",
    ] {
        t.line(key, is_bbl, -1, BBL_ONLY);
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
        t.line(key, !is_bbl, -1, NOT_BBL);
    }
    let flavor = t.enum_text("gcode_flavor");
    let marlin_firmware = flavor == "marlin2";
    t.line(
        "enable_power_loss_recovery",
        is_bbl || marlin_firmware,
        -1,
        "Power loss recovery requires a Bambu Lab printer or the Marlin firmware G-code flavor.",
    );
    let is_belt = t.bool("belt_printer", 0);
    let belt_tilt_reason = "Build plate tilt is derived from the belt tilt on belt printers.";
    t.field("build_plate_tilt_x", !is_belt, -1, belt_tilt_reason);
    t.field("build_plate_tilt_y", !is_belt, -1, belt_tilt_reason);
    let belt_reason = "Enable belt printer mode to use this setting.";
    for key in [
        "belt_printer_infinite_y",
        "belt_slice_rotation_angle",
        "belt_slice_rotation",
    ] {
        t.line(key, is_belt, -1, belt_reason);
    }
    for key in ["gcode_remap_x", "gcode_remap_y", "gcode_remap_z"] {
        t.line(key, is_belt, -1, belt_reason);
    }
    let rotation = t.enum_text("belt_slice_rotation");
    t.field(
        "belt_slice_rotation_angle",
        is_belt && rotation != "none",
        -1,
        "Enable belt printer mode and select a belt rotation axis to edit its angle.",
    );
    let expert = t.expert_or_above();
    t.line(
        "belt_frame_tilt_decouple",
        is_belt && expert,
        -1,
        "Enable belt printer mode and select Expert or Developer settings visibility to use this setting.",
    );
    t.line(
        "belt_frame_tilt_angle",
        is_belt && expert && t.bool("belt_frame_tilt_decouple", 0),
        -1,
        "Enable belt printer mode, select Expert or Developer settings visibility, and decouple the machine frame tilt to edit its angle.",
    );
    t.line("belt_support_floor_offset", is_belt, -1, BELT);
    t.line(
        "parallel_printheads_count",
        t.bool("support_parallel_printheads", 0),
        -1,
        "Enable support for parallel printheads to edit their count.",
    );
    let extruder_count = t.extruder_count();
    let exclusion_mode = t.enum_text("bed_exclude_volume_mode");
    t.field("bed_exclude_area", true, -1, "");
    t.line(
        "bed_exclude_volume_mode",
        extruder_count > 1,
        -1,
        "Collision volume mode selection requires multiple extruders.",
    );
    t.line(
        "bed_exclude_volumes",
        extruder_count <= 1 || exclusion_mode != "per_extruder",
        -1,
        "Select a shared collision volume mode or use a single-extruder printer to edit this setting.",
    );
    t.line(
        "fan_direction",
        t.bool("auxiliary_fan", 0),
        -1,
        "Enable the auxiliary fan to edit its direction.",
    );
    let cooling_filter = t.bool("support_cooling_filter", 0);
    t.line(
        "support_air_filtration",
        !cooling_filter,
        -1,
        "Air filtration and the cooling filter are alternative accessories; disable cooling filter support to use air filtration.",
    );
    t.line(
        "cooling_filter_enabled",
        cooling_filter,
        -1,
        "Enable cooling filter support in the printer profile to use this setting.",
    );
}

pub(super) fn run_machine_gcode(t: &mut Toggle<'_>) {
    t.line(
        "wrapping_detection_gcode",
        t.facts.printer.support_wrapping_detection,
        -1,
        "The selected printer does not support wrapping detection.",
    );
}
