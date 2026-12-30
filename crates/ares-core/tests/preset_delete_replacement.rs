use ares_core::preset_delete_replacement;
use serde_json::json;

fn catalog() -> String {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "A Root", "print_settings_id": "A Root", "version": "2.5.5.0", "from": "system", "layer_height": "0.2"},
        {"type": "process", "name": "Middle", "print_settings_id": "Middle", "version": "2.5.5.0", "from": "User", "layer_height": "0.2"},
        {"type": "process", "name": "Parent", "print_settings_id": "Parent", "version": "2.5.5.0", "from": "system", "layer_height": "0.2"},
        {"type": "process", "name": "Child", "print_settings_id": "Child", "version": "2.5.5.0", "from": "User", "inherits": "Parent"},
        {"type": "process", "name": "B Hidden", "print_settings_id": "B Hidden", "version": "2.5.5.0", "from": "User", "instantiation": "false"},
        {"type": "process", "name": "Z Root", "print_settings_id": "Z Root", "version": "2.5.5.0", "from": "User", "layer_height": "0.2"},
        {"type": "filament", "name": "Base Filament", "filament_settings_id": ["Base Filament"], "version": "2.5.5.0", "from": "system", "filament_type": ["PLA"]},
        {"type": "filament", "name": "Child Filament", "filament_settings_id": ["Child Filament"], "version": "2.5.5.0", "from": "User", "inherits": "Base Filament"}
    ]}]})
    .to_string()
}

#[test]
fn delete_replacement_uses_base_then_next_and_previous_visible_sorted() {
    let input = catalog();
    assert_eq!(
        preset_delete_replacement(&input, "process", "Child", &[]).unwrap(),
        Some("Parent".to_owned())
    );
    assert_eq!(
        preset_delete_replacement(&input, "process", "Middle", &[]).unwrap(),
        Some("Parent".to_owned())
    );
    assert_eq!(
        preset_delete_replacement(&input, "process", "Z Root", &[]).unwrap(),
        Some("Parent".to_owned())
    );
    assert_eq!(
        preset_delete_replacement(&input, "process", "A Root", &[]).unwrap(),
        Some("Child".to_owned())
    );
    assert_eq!(
        preset_delete_replacement(&input, "filament", "Child Filament", &[]).unwrap(),
        Some("Base Filament".to_owned())
    );
}

#[test]
fn delete_replacement_skips_hidden_presets() {
    let input = catalog();
    assert_eq!(
        preset_delete_replacement(&input, "process", "Parent", &[]).unwrap(),
        Some("Z Root".to_owned())
    );
    assert_eq!(
        preset_delete_replacement(&input, "process", "A Root", &[]).unwrap(),
        Some("Child".to_owned())
    );
}
