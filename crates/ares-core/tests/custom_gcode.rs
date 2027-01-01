//! Custom G-code placeholders (`EditGCodeDialog.cpp`, `PrintConfig.cpp`) and reserved tags.
use ares_core::custom_gcode::{
    CustomGcodePlaceholderNode, PlaceholderList, PlaceholderType, contains_reserved_tags,
    custom_gcode_definition_table, custom_gcode_full_config_default_keys,
    custom_gcode_option_placeholders, custom_gcode_placeholders, custom_gcode_preset_option_keys,
    custom_gcode_specific_placeholders, insert_custom_gcode_placeholder, reserved_keyword_message,
};

fn node<'a>(
    nodes: &'a [CustomGcodePlaceholderNode],
    key: &str,
) -> Option<&'a CustomGcodePlaceholderNode> {
    for item in nodes {
        if item.key.as_deref() == Some(key) {
            return Some(item);
        }
        if let Some(found) = node(&item.children, key) {
            return Some(found);
        }
    }
    None
}

#[test]
fn table_has_the_155_definitions_and_own_placeholder_map() {
    let table = custom_gcode_definition_table();
    assert_eq!(table.len(), 155);
    let specific = table
        .iter()
        .filter(|def| def.list == PlaceholderList::Specific)
        .count();
    assert_eq!(specific, 82);
    let maps = custom_gcode_specific_placeholders();
    assert_eq!(maps.len(), 16);
    assert_eq!(maps.iter().map(|entry| entry.key).collect::<Vec<_>>(), {
        let mut keys: Vec<_> = maps.iter().map(|entry| entry.key).collect();
        keys.sort_unstable();
        keys
    });
    let change = maps
        .iter()
        .find(|entry| entry.key == "change_filament_gcode")
        .unwrap();
    assert_eq!(change.placeholders.len(), 64);
    assert!(change.placeholders.contains(&"fan_speed"));
    assert!(
        maps.iter()
            .find(|entry| entry.key == "machine_start_gcode")
            .unwrap()
            .placeholders
            .is_empty()
    );
}

#[test]
fn tree_has_the_universal_groups_and_counts() {
    let tree = custom_gcode_placeholders("machine_start_gcode");
    assert_eq!(
        tree.iter()
            .map(|group| group.text.as_str())
            .collect::<Vec<_>>(),
        [
            "[Global] Slicing State",
            "Slicing State",
            "Print Statistics",
            "Objects Info",
            "Dimensions",
            "Temperatures",
            "Timestamps",
        ]
    );
    assert_eq!(tree[0].icon, "custom-gcode_slicing-state_global");
    assert_eq!(tree[0].children.len(), 2);
    assert_eq!(tree[0].children[0].icon, "lock_closed");
    assert_eq!(tree[0].children[0].text, "Read Only");
    assert_eq!(tree[0].children[0].children.len(), 1);
    assert_eq!(tree[0].children[1].icon, "lock_open");
    assert_eq!(tree[0].children[1].children.len(), 4);
    let counts: Vec<_> = tree
        .iter()
        .skip(1)
        .map(|group| group.children.len())
        .collect();
    assert_eq!(counts, [14, 20, 6, 9, 8, 7]);
    assert!(tree.iter().all(|group| !group.expanded));

    let change = custom_gcode_placeholders("change_filament_gcode");
    assert_eq!(change.len(), 8);
    let specific = &change[7];
    assert_eq!(specific.text, "Specific for change_filament_gcode");
    assert_eq!(specific.icon, "custom-gcode_gcode");
    assert!(specific.expanded);
    assert_eq!(specific.children.len(), 63);
    assert!(node(&specific.children, "fan_speed").is_none());
    let next = node(&specific.children, "next_extruder").unwrap();
    assert_eq!(next.text, "next_extruder");
    assert_eq!(next.type_text.as_deref(), Some("integer"));
    assert_eq!(next.label_line.as_deref(), Some("Next extruder\n(integer)"));
    assert!(
        next.tooltip
            .as_deref()
            .unwrap()
            .starts_with("Index of the filament that is being loaded.")
    );
    assert_eq!(next.icon, "custom-gcode_single");

    let filament = custom_gcode_placeholders("filament_start_gcode");
    assert_eq!(filament.len(), 8);
    assert_eq!(filament[7].text, "Specific for filament_start_gcode");
    assert_eq!(filament[7].children.len(), 15);

    let imex = custom_gcode_placeholders("imex_mode_gcode");
    assert_eq!(imex.len(), 7);
    let position = node(&tree, "position").unwrap();
    assert_eq!(position.text, "position[]");
    assert_eq!(position.type_text.as_deref(), Some("float[]"));
    assert_eq!(position.icon, "custom-gcode_vector");
    let imex_placeholder = node(&imex, "imex_mode_gcode").unwrap();
    assert_eq!(imex_placeholder.text, "imex_mode_gcode");
    assert_eq!(imex_placeholder.type_text.as_deref(), Some("string"));
}

#[test]
fn long_tooltips_wrap_at_120_characters() {
    let change = custom_gcode_placeholders("change_filament_gcode");
    let tooltip = node(&change, "layer_num")
        .unwrap()
        .tooltip
        .as_deref()
        .unwrap();
    assert!(tooltip.lines().all(|line| line.chars().count() <= 120));
    assert!(tooltip.contains('\n'));
}

#[test]
fn insertion_rules_cover_scalar_vector_and_utf16_positions() {
    let machine = custom_gcode_placeholders("machine_end_gcode");
    let scalar = node(&machine, "layer_num").unwrap();
    let vector = node(&machine, "position").unwrap();

    let middle = insert_custom_gcode_placeholder("G1 X1\nM104", 3, &scalar.text);
    assert_eq!(middle.inserted, "layer_num");
    assert_eq!((middle.selection_start, middle.selection_end), (12, 12));
    let end = insert_custom_gcode_placeholder("G1", 2, &scalar.text);
    assert_eq!(end.inserted, "\nlayer_num");
    assert_eq!((end.selection_start, end.selection_end), (12, 12));
    let empty = insert_custom_gcode_placeholder("", 0, &scalar.text);
    assert_eq!(empty.inserted, "\nlayer_num");
    assert_eq!((empty.selection_start, empty.selection_end), (10, 10));

    let vector_end = insert_custom_gcode_placeholder("G1", 2, &vector.text);
    assert_eq!(vector_end.inserted, "\nposition[]");
    assert_eq!(
        (vector_end.selection_start, vector_end.selection_end),
        (12, 12)
    );
    let vector_middle = insert_custom_gcode_placeholder("A B", 2, &vector.text);
    assert_eq!(vector_middle.inserted, "position[]");
    assert_eq!(
        (vector_middle.selection_start, vector_middle.selection_end),
        (11, 11)
    );

    let umlaut = insert_custom_gcode_placeholder("; äöü\nG1", 8, &scalar.text);
    assert_eq!(umlaut.inserted, "\nlayer_num");
    assert_eq!((umlaut.selection_start, umlaut.selection_end), (18, 18));
    let umlaut_middle = insert_custom_gcode_placeholder("; äöü\nG1", 6, &scalar.text);
    assert_eq!(umlaut_middle.inserted, "layer_num");
    assert_eq!(
        (umlaut_middle.selection_start, umlaut_middle.selection_end),
        (15, 15)
    );

    let chinese = insert_custom_gcode_placeholder("; 中文", 4, &scalar.text);
    assert_eq!(chinese.inserted, "\nlayer_num");
    assert_eq!((chinese.selection_start, chinese.selection_end), (14, 14));
    let chinese_middle = insert_custom_gcode_placeholder("; 中文", 2, &scalar.text);
    assert_eq!(chinese_middle.inserted, "layer_num");
    assert_eq!(
        (chinese_middle.selection_start, chinese_middle.selection_end),
        (11, 11)
    );

    let current = insert_custom_gcode_placeholder("G1", 2, "x[current_extruder]");
    assert_eq!(current.inserted, "\nx[current_extruder]");
    assert_eq!((current.selection_start, current.selection_end), (5, 21));
}

#[test]
fn option_placeholders_use_the_config_def_and_other_presets_table() {
    let keys = [
        "layer_height",
        "filament_type",
        "print_preset",
        "nozzle_temperature",
    ];
    let nodes = custom_gcode_option_placeholders(&keys);
    assert_eq!(nodes.len(), keys.len());
    assert_eq!(nodes[0].key.as_deref(), Some("layer_height"));
    assert_eq!(nodes[0].text, "layer_height");
    assert_eq!(nodes[0].type_text.as_deref(), Some("float"));
    assert_eq!(nodes[0].icon, "custom-gcode_single");
    assert_eq!(
        nodes[0].label_line.as_deref(),
        Some("Layer height\n(float)")
    );
    assert_eq!(nodes[1].text, "filament_type[]");
    assert_eq!(nodes[1].type_text.as_deref(), Some("string[]"));
    assert_eq!(nodes[1].icon, "custom-gcode_vector");
    assert_eq!(nodes[2].key.as_deref(), Some("print_preset"));
    assert_eq!(nodes[2].text, "print_preset");
    assert_eq!(nodes[2].type_text.as_deref(), Some("string"));
    assert!(nodes[3].label_line.as_deref().unwrap().contains(" > "));
    assert!(nodes.iter().all(|node| node.children.is_empty()));
    assert!(custom_gcode_option_placeholders(&["missing"]).is_empty());
    let process = custom_gcode_preset_option_keys("process");
    assert!(process.contains(&"layer_height"));
    assert!(!process.contains(&"curr_bed_type"));
    let filament = custom_gcode_preset_option_keys("filament");
    assert!(filament.contains(&"filament_type"));
    let machine = custom_gcode_preset_option_keys("machine");
    assert!(machine.contains(&"nozzle_diameter"));
    let full = custom_gcode_full_config_default_keys();
    assert!(full.contains(&"layer_height"));
    assert!(full.contains(&"filament_extruder_variant"));
    assert!(!full.contains(&"inherits"));
}
#[test]
fn reserved_tags_use_the_vendor_list_and_stop_at_five() {
    assert_eq!(
        contains_reserved_tags("G1 X1\n  ;TYPE:Custom\n;TYPE:Other\n", 5, false),
        ["TYPE:Custom", "TYPE:Other"]
    );
    assert_eq!(
        contains_reserved_tags(
            ";TYPE:1\n;TYPE:2\n;TYPE:3\n;TYPE:4\n;TYPE:5\n;TYPE:6\n",
            5,
            false
        )
        .len(),
        5
    );
    assert_eq!(
        contains_reserved_tags("; FEATURE: Custom", 5, true),
        [" FEATURE: Custom"]
    );
    assert!(contains_reserved_tags(";TYPE:Custom", 5, true).is_empty());
    assert!(contains_reserved_tags("; FEATURE: Custom", 5, false).is_empty());
    assert_eq!(
        contains_reserved_tags(";X\n;  \nG1 ;TYPE:Custom\n;TYPE:ok", 5, false),
        ["TYPE:ok"]
    );
    assert_eq!(contains_reserved_tags(";TYPE:ok", 0, false).len(), 1);
    assert!(contains_reserved_tags("G1 ;TYPE:inline\n;X", 5, false).is_empty());
}

#[test]
fn reserved_message_is_the_window_text_with_title() {
    let one =
        reserved_keyword_message("Machine start G-code", &["TYPE:Custom".to_owned()]).unwrap();
    assert_eq!(one.title, "Reserved keywords found in Machine start G-code");
    assert_eq!(
        one.message,
        "Following line :\n;TYPE:Custom\n contains reserved keywords.\nPlease remove it, or G-code visualization and print time estimation will be broken."
    );
    let two = reserved_keyword_message(
        "Machine start G-code",
        &["TYPE:A".to_owned(), "TYPE:B".to_owned()],
    )
    .unwrap();
    assert_eq!(
        two.message,
        "Following lines :\n;TYPE:A\n;TYPE:B\n contain reserved keywords.\nPlease remove them, or G-code visualization and print time estimation will be broken."
    );
    assert!(reserved_keyword_message("Machine start G-code", &[]).is_none());
    assert!(
        custom_gcode_definition_table()
            .iter()
            .any(|def| def.kind == PlaceholderType::None && def.key == "fan_speed")
    );
}
