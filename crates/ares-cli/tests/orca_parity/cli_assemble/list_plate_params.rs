use super::{json, list_object_params::compare_list_with_check};

#[test]
fn fixed_plate_without_overrides_keeps_process_walls() {
    compare(false, Case::Control);
}

#[test]
fn arranged_plate_without_overrides_keeps_process_walls() {
    compare(true, Case::Control);
}

#[test]
fn fixed_plate_applies_wall_override() {
    compare(false, Case::Override);
}

#[test]
fn arranged_plate_applies_wall_override() {
    compare(true, Case::Override);
}

#[test]
fn fixed_list_applies_settings_to_selected_plate() {
    compare(false, Case::SelectOverride);
}

#[test]
fn arranged_list_applies_settings_to_selected_plate() {
    compare(true, Case::SelectOverride);
}

#[test]
fn fixed_list_does_not_apply_unselected_plate_settings() {
    compare(false, Case::SelectOther);
}

#[test]
fn arranged_list_does_not_apply_unselected_plate_settings() {
    compare(true, Case::SelectOther);
}

#[test]
fn fixed_list_applies_settings_on_second_plate() {
    compare(false, Case::SelectSecondOverride);
}

#[test]
fn arranged_list_applies_settings_on_second_plate() {
    compare(true, Case::SelectSecondOverride);
}

enum Case {
    Control,
    Override,
    SelectOverride,
    SelectOther,
    SelectSecondOverride,
}

fn compare(need_arrange: bool, case: Case) {
    let control = json!({
        "plate_name":"Control", "need_arrange":need_arrange,
        "objects":[{"path":"small.stl", "count":1, "filaments":[1], "pos_x":[110], "pos_y":[110]}]
    });
    let mut overridden = control.clone();
    overridden["plate_name"] = json!("Override");
    overridden["plate_params"] = json!({"wall_loops":"1"});
    let (plates, selected, expected_inner_walls) = match case {
        Case::Control => (vec![control], 1, 5),
        Case::Override => (vec![overridden], 1, 0),
        Case::SelectOverride => (vec![overridden, control], 1, 0),
        Case::SelectOther => (vec![overridden, control], 2, 5),
        Case::SelectSecondOverride => (vec![control, overridden], 2, 0),
    };
    compare_list_with_check(json!({"plates":plates}), selected, |gcode, root| {
        let walls = |kind| gcode.lines().filter(|&line| line == kind).count();
        assert_eq!(walls(";TYPE:Outer wall"), 5, "{root:?}");
        assert_eq!(walls(";TYPE:Inner wall"), expected_inner_walls, "{root:?}");
    });
}
