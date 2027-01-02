use super::tokens::{Rng, random_value, switched_value};
use ares_core::config_rules::{
    ConfigRuleFacts, ConfigRulePage, FilamentRuleFacts, PrinterRuleFacts,
};
use ares_core::{
    BeltRotationAxis, GCodeFlavor, OptionMode, PrinterStructure, WipeTowerType, option_definition,
};
use std::collections::BTreeMap;
const RULE_KEYS: &str = "accel_to_decel_enable accel_to_decel_factor adaptive_infill_gradient adaptive_infill_interior_density adaptive_infill_mode belt_purge_tower_width bottom_layer_direction bottom_shell_layers bottom_shell_thickness bottom_surface_density bottom_surface_filament_id bottom_surface_fill_order bottom_surface_pattern bridge_acceleration bridge_angle bridge_no_support bridge_speed brim_ears_detection_length brim_ears_max_angle brim_ears_outer_only brim_flow_ratio brim_object_gap brim_type brim_use_efc_outline brim_width center_of_surface_pattern combine_brims default_acceleration default_jerk default_junction_deviation detect_overhang_wall detect_thin_wall draft_shield elefant_foot_compensation elefant_foot_compensation_layers elefant_foot_layers_density enable_arc_fitting enable_overhang_speed enable_prime_tower enable_support enable_tower_interface_cooldown_during_tower enable_tower_interface_features enable_wrapping_detection ensure_vertical_shell_thickness exclude_object exclude_object_tolerance extra_brim_width extra_perimeters_on_overhangs extrusion_rate_smoothing_external_perimeter_only fill_multiline filter_out_gap_fill first_layer_flow_ratio flush_into_infill flush_into_objects flush_into_support fuzzy_skin fuzzy_skin_first_layer fuzzy_skin_layers_between_ripple_offset fuzzy_skin_mode fuzzy_skin_noise_type fuzzy_skin_octaves fuzzy_skin_persistence fuzzy_skin_point_distance fuzzy_skin_ripple_offset fuzzy_skin_ripples_per_layer fuzzy_skin_scale fuzzy_skin_thickness gap_fill_flow_ratio gap_fill_target gap_infill_speed gyroid_optimized hole_to_polyhole hole_to_polyhole_max_edges hole_to_polyhole_threshold hole_to_polyhole_twisted independent_support_layer_height infill_anchor infill_anchor_max infill_combination infill_combination_max_layer_height infill_complete_top infill_direction infill_jerk infill_lock_depth infill_overhang_angle infill_shift_step infill_wall_overlap initial_layer_acceleration initial_layer_jerk initial_layer_min_bead_width initial_layer_travel_acceleration initial_layer_travel_jerk inner_wall_acceleration inner_wall_filament_id inner_wall_flow_ratio inner_wall_jerk inner_wall_line_width inner_wall_speed interlocking_beam interlocking_beam_layer_count interlocking_beam_width interlocking_boundary_avoidance interlocking_depth interlocking_orientation internal_bridge_angle internal_bridge_speed internal_solid_filament_id internal_solid_infill_acceleration internal_solid_infill_flow_ratio internal_solid_infill_pattern ironing_angle ironing_angle_fixed ironing_expansion ironing_flow ironing_inset ironing_pattern ironing_spacing ironing_speed ironing_type lateral_lattice_angle_1 lateral_lattice_angle_2 leading_brim_length lightning_overhang_angle lightning_prune_angle lightning_straightening_angle make_overhang_printable make_overhang_printable_angle make_overhang_printable_hole_size max_bridge_length max_travel_detour_distance max_volumetric_extrusion_rate_slope max_volumetric_extrusion_rate_slope_segment_length min_bead_width min_feature_size min_length_factor min_skirt_length min_width_top_surface minimum_sparse_infill_area mmu_segmented_region_interlocking_depth only_one_wall_first_layer only_one_wall_top ooze_prevention outer_wall_acceleration outer_wall_filament_id outer_wall_flow_ratio outer_wall_jerk outer_wall_line_width outer_wall_speed overhang_1_4_speed overhang_2_4_speed overhang_3_4_speed overhang_4_4_speed overhang_flow_ratio overhang_reverse overhang_reverse_internal_only overhang_reverse_threshold preheat_steps preheat_time prime_tower_brim_width prime_tower_enable_framework prime_tower_infill_gap prime_tower_skip_points prime_tower_width prime_volume print_order print_sequence raft_contact_distance raft_expansion raft_first_layer_density raft_first_layer_expansion raft_layers reduce_crossing_wall relative_bridge_angle role_based_wipe_speed scarf_angle_threshold scarf_joint_flow_ratio scarf_joint_speed scarf_overhang_threshold seam_position seam_slope_conditional seam_slope_entire_loop seam_slope_inner_walls seam_slope_min_length seam_slope_start_height seam_slope_steps seam_slope_type separated_infills set_other_flow_ratios single_extruder_multi_material_priming single_loop_draft_shield skeleton_infill_density skeleton_infill_line_width skin_infill_density skin_infill_depth skin_infill_line_width skirt_distance skirt_height skirt_loops skirt_speed skirt_start_angle skirt_type slowdown_for_curled_perimeters small_area_infill_flow_compensation small_area_infill_flow_compensation_model small_perimeter_speed small_perimeter_threshold small_support_perimeter_speed small_support_perimeter_threshold solid_infill_direction solid_infill_rotate_template sparse_infill_acceleration sparse_infill_density sparse_infill_filament_id sparse_infill_flow_ratio sparse_infill_line_width sparse_infill_pattern sparse_infill_rotate_template sparse_infill_smooth_factor sparse_infill_speed spiral_finishing_flow_ratio spiral_mode spiral_mode_max_xy_smoothing spiral_mode_smooth spiral_starting_flow_ratio staggered_inner_seams standby_temperature_delta support_angle support_base_pattern support_base_pattern_spacing support_bottom_interface_spacing support_bottom_z_distance support_critical_regions_only support_expansion support_filament support_flow_ratio support_interface_bottom_layers support_interface_filament support_interface_flow_ratio support_interface_loop_pattern support_interface_not_for_body support_interface_pattern support_interface_spacing support_interface_top_layers support_ironing support_ironing_flow support_ironing_pattern support_ironing_spacing support_object_first_layer_gap support_object_xy_distance support_on_build_plate_only support_style support_threshold_angle support_threshold_overlap support_top_z_distance support_type symmetric_infill_y_axis timelapse_type toolchange_cyclic_first_layer toolchange_cyclic_order toolchange_ordering top_layer_direction top_shell_layers top_shell_thickness top_surface_acceleration top_surface_density top_surface_expansion top_surface_expansion_direction top_surface_expansion_margin top_surface_filament_id top_surface_fill_order top_surface_jerk top_surface_line_width top_surface_pattern top_surface_speed travel_acceleration travel_jerk tree_support_angle_slow tree_support_auto_brim tree_support_branch_angle tree_support_branch_angle_organic tree_support_branch_diameter tree_support_branch_diameter_angle tree_support_branch_diameter_organic tree_support_branch_distance tree_support_branch_distance_organic tree_support_brim_width tree_support_tip_diameter tree_support_top_rate unsupported_wall_last wall_distribution_count wall_generator wall_loops wall_maximum_deviation wall_maximum_resolution wall_sequence wall_transition_angle wall_transition_filter_deviation wall_transition_length wipe_inward wipe_inward_distance wipe_speed wipe_tower_bridging wipe_tower_cone_angle wipe_tower_extra_flow wipe_tower_extra_rib_length wipe_tower_extra_spacing wipe_tower_fillet_wall wipe_tower_max_purge_speed wipe_tower_no_sparse_layers wipe_tower_rib_width wipe_tower_rotation_angle wipe_tower_sparse_layers_combination wipe_tower_wall_type zaa_dont_alternate_fill_direction zaa_enabled zaa_min_z zaa_minimize_perimeter_height";
#[derive(Clone)]
pub enum CaseCall {
    Toggle,
    Update {
        answers: Vec<&'static str>,
        checkboxes: Vec<bool>,
    },
    CheckLayerHeight {
        answers: Vec<&'static str>,
        checkboxes: Vec<bool>,
    },
    ShowSpiral {
        is_object_config: bool,
        answers: Vec<&'static str>,
        checkboxes: Vec<bool>,
    },
    Tab {
        opt_key: &'static str,
        value: &'static str,
        answers: Vec<&'static str>,
        checkboxes: Vec<bool>,
    },
    Change {
        opt_key: &'static str,
        value: &'static str,
        answers: Vec<&'static str>,
        checkboxes: Vec<bool>,
    },
    FilamentToggle,
    FilamentUpdate {
        answers: Vec<&'static str>,
        checkboxes: Vec<bool>,
    },
    FilamentChange {
        opt_key: &'static str,
        value: &'static str,
        answers: Vec<&'static str>,
        checkboxes: Vec<bool>,
    },
    PrinterToggle {
        page: &'static str,
        answers: Vec<&'static str>,
        checkboxes: Vec<bool>,
    },
    PrinterUpdate(super::printer_update_cases::PrinterUpdateCall),
    PrinterExtruderCount(super::printer_extruder_count_cases::ExtruderCountCall),
    PrinterChange {
        page: &'static str,
        opt_key: &'static str,
        value: &'static str,
        auto_calculate_flush: bool,
        active_extruder: i32,
        answers: Vec<&'static str>,
        checkboxes: Vec<bool>,
    },
}
pub struct Sequence {
    pub label: String,
    pub steps: Vec<Case>,
}

#[derive(Clone)]
pub struct Case {
    pub label: String,
    pub config: BTreeMap<&'static str, String>,
    pub facts: ConfigRuleFacts,
    pub call: CaseCall,
}

fn profile(index: usize) -> PrinterRuleFacts {
    let base = PrinterRuleFacts {
        gcode_flavor: GCodeFlavor::MarlinFirmware,
        belt_printer: false,
        belt_slice_rotation: BeltRotationAxis::X,
        belt_slice_rotation_angle: 0.0,
        machine_max_junction_deviation: 0.0,
        single_extruder_multi_material: false,
        wipe_tower_type: WipeTowerType::Type2,
        enable_belt_purge_tower: false,
        purge_in_prime_tower: false,
        support_wrapping_detection: true,
        printer_structure: PrinterStructure::Undefine,
        min_layer_height: vec![0.05],
        max_layer_height: vec![0.3],
        extruder_max_nozzle_count: vec![Some(1)],
        auxiliary_fan: false,
        support_air_filtration: true,
        support_multi_bed_types: false,
        pellet_modded_printer: false,
        support_chamber_temp_control: true,
        enable_long_retraction_when_cut: 0,
        nozzle_diameter: vec![0.4],
        retract_before_wipe: vec![100.0],
        retract_after_wipe: vec![0.0],
    };
    match index % 8 {
        0 => PrinterRuleFacts {
            single_extruder_multi_material: true,
            wipe_tower_type: WipeTowerType::Type1,
            purge_in_prime_tower: true,
            support_wrapping_detection: true,
            ..base
        },
        1 => PrinterRuleFacts {
            belt_printer: true,
            belt_slice_rotation: BeltRotationAxis::None,
            belt_slice_rotation_angle: 0.0,
            enable_belt_purge_tower: true,
            support_wrapping_detection: false,
            ..base
        },
        2 => PrinterRuleFacts {
            belt_printer: true,
            belt_slice_rotation: BeltRotationAxis::X,
            belt_slice_rotation_angle: 30.0,
            enable_belt_purge_tower: true,
            support_wrapping_detection: false,
            ..base
        },
        3 => PrinterRuleFacts {
            belt_printer: true,
            belt_slice_rotation: BeltRotationAxis::Y,
            belt_slice_rotation_angle: -85.0,
            support_wrapping_detection: false,
            ..base
        },
        4 => PrinterRuleFacts {
            belt_printer: true,
            belt_slice_rotation: BeltRotationAxis::Z,
            belt_slice_rotation_angle: 45.0,
            support_wrapping_detection: false,
            ..base
        },
        5 => PrinterRuleFacts {
            gcode_flavor: GCodeFlavor::Klipper,
            wipe_tower_type: WipeTowerType::Type2,
            support_wrapping_detection: false,
            ..base
        },
        6 => PrinterRuleFacts {
            machine_max_junction_deviation: 0.02,
            wipe_tower_type: WipeTowerType::Type2,
            support_wrapping_detection: true,
            ..base
        },
        _ => PrinterRuleFacts {
            gcode_flavor: GCodeFlavor::MarlinLegacy,
            single_extruder_multi_material: false,
            purge_in_prime_tower: true,
            support_wrapping_detection: false,
            ..base
        },
    }
}

pub(super) fn page(index: usize) -> ConfigRulePage {
    [
        ConfigRulePage::Global,
        ConfigRulePage::Plate,
        ConfigRulePage::Object,
        ConfigRulePage::Part,
        ConfigRulePage::HeightRange,
    ][index % 5]
}

pub(super) fn mode(index: usize) -> OptionMode {
    [
        OptionMode::Simple,
        OptionMode::Advanced,
        OptionMode::Expert,
        OptionMode::Develop,
    ][index % 4]
}

pub(super) fn context(index: usize) -> ConfigRuleFacts {
    ConfigRuleFacts {
        printer: profile(index),
        page: page(index / 3),
        filament_page: ares_core::config_rules::FilamentRulePage::Filament,
        printer_page: Default::default(),
        project_bed_type: Some(ares_core::ProjectBedType::CoolPlate),
        mode: mode(index / 7),
        variant_index: (index % 4) as i32,
        is_bbl_printer: index.is_multiple_of(2),
        filaments: vec![FilamentRuleFacts::default()],
        mixed_filaments: Vec::new(),
        model_materials: Vec::new(),
        has_variable_layer: false,
        no_warn_mixed_sublayer_variable_layer: false,
        plate_filament_ids: BTreeMap::new(),
    }
}

fn random_printer(rng: &mut Rng) -> PrinterRuleFacts {
    let flavors = [
        GCodeFlavor::MarlinLegacy,
        GCodeFlavor::Klipper,
        GCodeFlavor::MarlinFirmware,
        GCodeFlavor::RepRapFirmware,
    ];
    let axes = [
        BeltRotationAxis::None,
        BeltRotationAxis::X,
        BeltRotationAxis::Y,
        BeltRotationAxis::Z,
    ];
    let angles = [
        -90.0, -30.0, -1.0, 0.0, 0.5, 1.0, 30.0, 84.9, 85.0, 85.1, 90.0,
    ];
    let jds = [0.0, 0.001, 0.02, -1.0];
    let towers = [WipeTowerType::Type1, WipeTowerType::Type2];
    let structures = [
        PrinterStructure::Undefine,
        PrinterStructure::CoreXy,
        PrinterStructure::I3,
        PrinterStructure::Hbot,
        PrinterStructure::Delta,
    ];
    let min_limits = [0.0, 0.05, 0.1, 0.2];
    let max_limits = [0.0, 0.2, 0.3, 0.4];
    PrinterRuleFacts {
        gcode_flavor: flavors[(rng.next() % 4) as usize],
        belt_printer: rng.next() & 1 == 0,
        belt_slice_rotation: axes[(rng.next() % 4) as usize],
        belt_slice_rotation_angle: angles[(rng.next() % angles.len() as u64) as usize],
        machine_max_junction_deviation: jds[(rng.next() % 4) as usize],
        single_extruder_multi_material: rng.next() & 1 == 0,
        wipe_tower_type: towers[(rng.next() % 2) as usize],
        enable_belt_purge_tower: rng.next() & 1 == 0,
        purge_in_prime_tower: rng.next() & 1 == 0,
        support_wrapping_detection: rng.next() & 1 == 0,
        printer_structure: structures[(rng.next() % structures.len() as u64) as usize],
        min_layer_height: vec![min_limits[(rng.next() % 4) as usize]],
        max_layer_height: vec![max_limits[(rng.next() % 4) as usize]],
        extruder_max_nozzle_count: vec![Some(if rng.next().is_multiple_of(4) { 2 } else { 1 })],
        auxiliary_fan: rng.next() & 1 == 0,
        support_air_filtration: rng.next() & 1 == 0,
        support_multi_bed_types: rng.next() & 1 == 0,
        pellet_modded_printer: rng.next() & 1 == 0,
        support_chamber_temp_control: rng.next() & 1 == 0,
        enable_long_retraction_when_cut: (rng.next() % 3) as i64,
        nozzle_diameter: vec![0.4, 0.4],
        retract_before_wipe: vec![(rng.next() % 101) as f64],
        retract_after_wipe: vec![(rng.next() % 101) as f64],
    }
}

fn random_facts(rng: &mut Rng) -> ConfigRuleFacts {
    ConfigRuleFacts {
        printer: random_printer(rng),
        page: page((rng.next() % 5) as usize),
        filament_page: ares_core::config_rules::FilamentRulePage::Filament,
        printer_page: Default::default(),
        project_bed_type: None,
        mode: mode((rng.next() % 4) as usize),
        variant_index: (rng.next() % 4) as i32,
        is_bbl_printer: rng.next() & 1 == 0,
        filaments: vec![FilamentRuleFacts::default()],
        mixed_filaments: Vec::new(),
        model_materials: Vec::new(),
        has_variable_layer: false,
        no_warn_mixed_sublayer_variable_layer: false,
        plate_filament_ids: BTreeMap::new(),
    }
}

pub fn rule_keys() -> Vec<&'static str> {
    RULE_KEYS
        .split_whitespace()
        .filter(|key| option_definition(key).is_some())
        .collect()
}

pub fn single_option_cases() -> (Vec<Case>, Vec<&'static str>) {
    let mut cases = Vec::new();
    let mut skipped = Vec::new();
    for (index, def) in ares_core::option_definitions().iter().enumerate() {
        let Some(value) = switched_value(def) else {
            skipped.push(def.key);
            continue;
        };
        let mut config = std::collections::BTreeMap::new();
        config.insert(def.key, value);
        cases.push(Case {
            label: format!("single option {}", def.key),
            config,
            facts: context(index),
            call: CaseCall::Toggle,
        });
    }
    (cases, skipped)
}

pub fn default_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for index in 0..80 {
        cases.push(Case {
            label: format!("defaults context {index}"),
            config: BTreeMap::new(),
            facts: context(index),
            call: CaseCall::Toggle,
        });
    }
    cases
}

pub fn random_cases(count: usize) -> Vec<Case> {
    let mut rng = Rng::new(0x665_2026_1228);
    let keys = rule_keys();
    let mut cases = Vec::with_capacity(count);
    for index in 0..count {
        let mut config = std::collections::BTreeMap::new();
        let picks = 1 + (rng.next() % 45) as usize;
        for _ in 0..picks {
            let key = keys[(rng.next() % keys.len() as u64) as usize];
            if let Some(value) = random_value(&mut rng, key) {
                config.insert(key, value);
            }
        }
        cases.push(Case {
            label: format!("random {index}"),
            config,
            facts: random_facts(&mut rng),
            call: CaseCall::Toggle,
        });
    }
    cases
}

pub fn v255_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for (label, config, printer) in [
        (
            "spiral bottom_shell_thickness with layers",
            vec![("spiral_mode", "1"), ("bottom_shell_layers", "1")],
            profile(0),
        ),
        (
            "spiral bottom_shell_thickness zero layers",
            vec![("spiral_mode", "1"), ("bottom_shell_layers", "0")],
            profile(0),
        ),
        (
            "prime_volume type 1",
            vec![
                ("enable_prime_tower", "1"),
                ("purge_in_prime_tower", "0"),
                ("single_extruder_multi_material", "0"),
            ],
            profile(1),
        ),
        (
            "prime_volume type 2",
            vec![
                ("enable_prime_tower", "1"),
                ("purge_in_prime_tower", "0"),
                ("single_extruder_multi_material", "0"),
            ],
            profile(2),
        ),
        (
            "lightning without infill",
            vec![
                ("sparse_infill_pattern", "lightning"),
                ("sparse_infill_density", "0"),
            ],
            profile(0),
        ),
        (
            "lightning with infill",
            vec![
                ("sparse_infill_pattern", "lightning"),
                ("sparse_infill_density", "20"),
            ],
            profile(0),
        ),
    ] {
        let mut facts = context(0);
        facts.printer = printer;
        facts.is_bbl_printer = false;
        facts.page = ConfigRulePage::Global;
        cases.push(Case {
            label: format!("v2.5.5 {label}"),
            config: config
                .into_iter()
                .map(|(key, value)| (key, value.to_owned()))
                .collect(),
            facts,
            call: CaseCall::Toggle,
        });
    }
    cases
}
