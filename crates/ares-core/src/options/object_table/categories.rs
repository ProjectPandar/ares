//! `SettingsFactory` category lists (`GUI_Factories.cpp:105-297`).

use serde::Serialize;

use super::ObjectTableColumn;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimpleSettingData {
    pub key: &'static str,
    pub label: Option<&'static str>,
    pub priority: u32,
}

const fn setting(key: &'static str, priority: u32) -> SimpleSettingData {
    SimpleSettingData {
        key,
        label: None,
        priority,
    }
}

const fn setting_label(key: &'static str, label: &'static str, priority: u32) -> SimpleSettingData {
    SimpleSettingData {
        key,
        label: Some(label),
        priority,
    }
}

/// `SettingsFactory::OBJECT_CATEGORY_SETTINGS` (`GUI_Factories.cpp:105-131`).
pub fn object_category_settings(category: &str) -> Option<&'static [SimpleSettingData]> {
    const QUALITY: &[SimpleSettingData] = &[
        setting("layer_height", 1),
        setting("seam_position", 2),
        setting("slice_closing_radius", 3),
        setting("resolution", 4),
        setting("xy_hole_compensation", 5),
        setting("xy_contour_compensation", 6),
        setting("elefant_foot_compensation", 7),
        setting("make_overhang_printable_angle", 8),
        setting("make_overhang_printable_hole_size", 9),
        setting("wall_sequence", 10),
        setting("precise_z_height", 10),
    ];
    const SUPPORT: &[SimpleSettingData] = &[
        setting("brim_type", 1),
        setting("brim_width", 2),
        setting("leading_brim_length", 3),
        setting("extra_brim_width", 4),
        setting("brim_object_gap", 5),
        setting("brim_flow_ratio", 6),
        setting("brim_use_efc_outline", 7),
        setting("enable_support", 8),
        setting("support_type", 9),
        setting("support_threshold_angle", 10),
        setting("support_threshold_overlap", 11),
        setting("support_on_build_plate_only", 12),
        setting("support_filament", 13),
        setting("support_interface_filament", 14),
        setting("support_expansion", 15),
        setting("support_style", 16),
        setting("tree_support_brim_width", 17),
        setting("tree_support_branch_angle", 18),
        setting("tree_support_branch_angle_organic", 19),
        setting("tree_support_wall_count", 20),
        setting("tree_support_branch_diameter_angle", 21),
        setting("support_bottom_z_distance", 22),
        setting("support_top_z_distance", 23),
        setting("support_base_pattern", 24),
        setting("support_base_pattern_spacing", 25),
        setting("support_interface_top_layers", 26),
        setting("support_interface_bottom_layers", 27),
        setting("support_interface_spacing", 28),
        setting("support_bottom_interface_spacing", 29),
        setting("support_object_xy_distance", 30),
        setting("bridge_no_support", 31),
        setting("max_bridge_length", 32),
        setting("support_critical_regions_only", 33),
        setting("support_remove_small_overhang", 34),
        setting("support_object_first_layer_gap", 35),
    ];
    const SPEED: &[SimpleSettingData] = &[
        setting("support_speed", 12),
        setting("support_interface_speed", 13),
    ];
    match category {
        "Quality" => Some(QUALITY),
        "Support" => Some(SUPPORT),
        "Speed" => Some(SPEED),
        _ => None,
    }
}

/// `SettingsFactory::PART_CATEGORY_SETTINGS` (`GUI_Factories.cpp:133-201`).
pub fn part_category_settings(category: &str) -> Option<&'static [SimpleSettingData]> {
    const QUALITY: &[SimpleSettingData] = &[
        setting("ironing_type", 8),
        setting("ironing_flow", 9),
        setting("ironing_spacing", 10),
        setting("ironing_inset", 11),
        setting("bridge_flow", 11),
        setting("make_overhang_printable", 11),
        setting("bridge_density", 1),
        setting("ironing_expansion", 14),
        setting("zaa_enabled", 1),
        setting("zaa_minimize_perimeter_height", 2),
        setting("zaa_dont_alternate_fill_direction", 3),
        setting("zaa_min_z", 4),
    ];
    const STRENGTH: &[SimpleSettingData] = &[
        setting("wall_loops", 1),
        setting_label("top_shell_layers", "Top solid layers", 1),
        setting_label("top_shell_thickness", "Top minimum shell thickness", 1),
        setting_label("top_surface_density", "Top Surface Density", 1),
        setting("top_color_penetration_layers", 1),
        setting_label("bottom_shell_layers", "Bottom solid layers", 1),
        setting_label(
            "bottom_shell_thickness",
            "Bottom minimum shell thickness",
            1,
        ),
        setting_label("bottom_surface_density", "Bottom Surface Density", 1),
        setting("bottom_color_penetration_layers", 1),
        setting("sparse_infill_density", 1),
        setting("fill_multiline", 1),
        setting("sparse_infill_pattern", 1),
        setting("adaptive_infill_mode", 1),
        setting("adaptive_infill_interior_density", 1),
        setting("adaptive_infill_gradient", 1),
        setting("sparse_infill_smooth_factor", 1),
        setting("lateral_lattice_angle_1", 1),
        setting("lateral_lattice_angle_2", 1),
        setting("infill_overhang_angle", 1),
        setting("lightning_overhang_angle", 1),
        setting("lightning_prune_angle", 1),
        setting("lightning_straightening_angle", 1),
        setting("infill_anchor", 1),
        setting("infill_anchor_max", 1),
        setting("top_surface_pattern", 1),
        setting("top_surface_expansion", 1),
        setting("top_surface_expansion_margin", 1),
        setting("top_surface_expansion_direction", 1),
        setting("bottom_surface_pattern", 1),
        setting("internal_solid_infill_pattern", 1),
        setting("align_infill_direction_to_model", 1),
        setting("extra_solid_infills", 1),
        setting("infill_combination", 1),
        setting("infill_combination_max_layer_height", 1),
        setting("infill_wall_overlap", 1),
        setting("top_bottom_infill_wall_overlap", 1),
        setting("solid_infill_direction", 1),
        setting("top_layer_direction", 1),
        setting("bottom_layer_direction", 1),
        setting("infill_direction", 1),
        setting("bridge_angle", 1),
        setting("internal_bridge_angle", 1),
        setting("minimum_sparse_infill_area", 1),
    ];
    const SPEED: &[SimpleSettingData] = &[
        setting("outer_wall_speed", 1),
        setting("inner_wall_speed", 2),
        setting("sparse_infill_speed", 3),
        setting("top_surface_speed", 4),
        setting("internal_solid_infill_speed", 5),
        setting("enable_overhang_speed", 6),
        setting("overhang_1_4_speed", 7),
        setting("overhang_2_4_speed", 8),
        setting("overhang_3_4_speed", 9),
        setting("overhang_4_4_speed", 10),
        setting("bridge_speed", 11),
        setting("gap_infill_speed", 12),
        setting("internal_bridge_speed", 13),
    ];
    match category {
        "Quality" => Some(QUALITY),
        "Strength" => Some(STRENGTH),
        "Speed" => Some(SPEED),
        _ => None,
    }
}

/// `SettingsFactory::get_visible_options` (`GUI_Factories.cpp:222-268`):
/// part entries then object entries for an object row, sorted by priority.
pub fn visible_options(category: &str, is_part: bool) -> Vec<SimpleSettingData> {
    let mut options = part_category_settings(category).map_or_else(Vec::new, <[_]>::to_vec);
    if !is_part && let Some(object) = object_category_settings(category) {
        options.extend_from_slice(object);
    }
    options.sort_by_key(|setting| setting.priority);
    options
}

/// `SettingsFactory::get_all_visible_options` (`GUI_Factories.cpp:270-297`):
/// categories in name order, with object and part entries merged and sorted.
pub fn all_visible_options(is_part: bool) -> Vec<(String, Vec<SimpleSettingData>)> {
    let mut map = std::collections::BTreeMap::<String, Vec<SimpleSettingData>>::new();
    for category in ["Quality", "Strength", "Speed"] {
        if let Some(part) = part_category_settings(category) {
            map.insert(category.to_owned(), part.to_vec());
        }
    }
    if !is_part {
        for category in ["Quality", "Support", "Speed"] {
            let Some(object) = object_category_settings(category) else {
                continue;
            };
            let entry = map.entry(category.to_owned()).or_default();
            entry.extend_from_slice(object);
            entry.sort_by_key(|setting| setting.priority);
        }
    }
    map.into_iter().collect()
}

fn table_column_key(key: &str) -> bool {
    ObjectTableColumn::ALL
        .into_iter()
        .any(|column| column.from_config() && column.config_key() == Some(key))
}

fn object_category_key(key: &str) -> bool {
    ["Quality", "Support", "Speed"].iter().any(|category| {
        object_category_settings(category)
            .is_some_and(|list| list.iter().any(|setting| setting.key == key))
    })
}

fn part_category_key(key: &str) -> bool {
    ["Quality", "Strength", "Speed"].iter().any(|category| {
        part_category_settings(category)
            .is_some_and(|list| list.iter().any(|setting| setting.key == key))
    })
}

/// Whether `key` is a grid column or appears in the SettingsFactory categories shown
/// for an object row (object and part categories).
pub fn object_table_key(key: &str) -> bool {
    table_column_key(key) || object_category_key(key) || part_category_key(key)
}

/// Whether `key` is a grid column or appears in the SettingsFactory part categories.
pub fn part_table_key(key: &str) -> bool {
    table_column_key(key) || part_category_key(key)
}
