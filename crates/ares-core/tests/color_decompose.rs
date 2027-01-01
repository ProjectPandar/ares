use ares_core::{
    ColorDecomposeMode, ColorDecomposePhysicalFilament, color_decompose_hex_to_rgb,
    lookup_standard_recipe, recommend_from_physical_filaments,
};

#[test]
fn standard_recipe_lookup_matches_the_measured_table() {
    let target = color_decompose_hex_to_rgb("#965E9E").expect("colour");
    let recipe = lookup_standard_recipe(target, ColorDecomposeMode::Cmyw, "PLA Basic");
    assert!(recipe.valid);
    assert_eq!(recipe.matched_color_hex, "#965E9E");
    assert_eq!(recipe.components.len(), 2);
    assert_eq!(recipe.components[0].base_color, "Cyan");
    assert_eq!(recipe.components[0].ratio, 20);
    assert_eq!(recipe.components[1].base_color, "Magenta");
    assert_eq!(recipe.components[1].ratio, 80);
}

#[test]
fn physical_recommendation_reuses_an_exact_colour() {
    let target = color_decompose_hex_to_rgb("#1135B2").expect("colour");
    let filaments = [
        ColorDecomposePhysicalFilament {
            color_hex: "#BF3F3F".into(),
            name: "Red".into(),
            material_type: "PLA".into(),
            is_mixed: false,
            filament_index: 1,
        },
        ColorDecomposePhysicalFilament {
            color_hex: "#1135B2".into(),
            name: "Blue".into(),
            material_type: "PLA".into(),
            is_mixed: false,
            filament_index: 2,
        },
    ];
    let recipe = recommend_from_physical_filaments(target, &filaments, "PLA");
    assert!(recipe.valid);
    assert_eq!(recipe.mode, ColorDecomposeMode::MaterialList);
    assert_eq!(recipe.components.len(), 1);
    assert_eq!(recipe.components[0].filament_index, 2);
    assert_eq!(recipe.components[0].ratio, 100);
}
