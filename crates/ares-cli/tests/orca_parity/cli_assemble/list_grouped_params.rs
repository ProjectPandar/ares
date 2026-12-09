use super::{json, list_object_params::compare_plate};

#[test]
fn fixed_group_without_overrides_keeps_process_walls() {
    compare(false, [None, None], None, 10);
}

#[test]
fn arranged_group_without_overrides_keeps_process_walls() {
    compare(true, [None, None], None, 10);
}

#[test]
fn fixed_group_uses_first_member_settings() {
    compare(false, [Some("1"), Some("2")], None, 0);
}

#[test]
fn arranged_group_uses_first_member_settings() {
    compare(true, [Some("1"), Some("2")], None, 0);
}

#[test]
fn fixed_group_does_not_inherit_later_member_settings() {
    compare(false, [None, Some("1")], None, 10);
}

#[test]
fn arranged_group_does_not_inherit_later_member_settings() {
    compare(true, [None, Some("1")], None, 10);
}

#[test]
fn fixed_group_applies_assembled_settings() {
    compare(false, [None, None], Some("1"), 0);
}

#[test]
fn arranged_group_applies_assembled_settings() {
    compare(true, [None, None], Some("1"), 0);
}

#[test]
fn fixed_group_assembled_settings_override_first_member() {
    compare(false, [Some("1"), None], Some("2"), 10);
}

#[test]
fn arranged_group_assembled_settings_override_first_member() {
    compare(true, [Some("1"), None], Some("2"), 10);
}

fn compare(
    need_arrange: bool,
    member_walls: [Option<&str>; 2],
    group_walls: Option<&str>,
    inner_walls: usize,
) {
    let objects = std::array::from_fn::<_, 2, _>(|index| {
        let x = [100, 122][index];
        let mut object = json!({
            "path":"small.stl", "count":1, "assemble_index":[7], "filaments":[1],
            "pos_x":[x], "pos_y":[110]
        });
        if let Some(walls) = member_walls[index] {
            object["print_params"] = json!({"wall_loops":walls});
        }
        object
    });
    let mut plate = json!({"plate_name":"GroupedSettings", "objects":objects});
    if let Some(walls) = group_walls {
        plate["assembled_params"] =
            json!([{"assemble_index":7, "print_params":{"wall_loops":walls}}]);
    }
    compare_plate(plate, need_arrange, inner_walls);
}
