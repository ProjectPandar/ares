use super::{Value, json, list_object_params::compare_plate_with_check};

const UNIFORM: &[&str] = &["0.2"; 5];
const VARIABLE: &[&str] = &["0.2", "0.2", "0.1", "0.1", "0.1", "0.1", "0.2"];

#[test]
fn fixed_object_without_ranges_keeps_uniform_layers() {
    compare(false, Scope::Independent, false);
}

#[test]
fn arranged_object_without_ranges_keeps_uniform_layers() {
    compare(true, Scope::Independent, false);
}

#[test]
fn fixed_group_without_ranges_keeps_uniform_layers() {
    compare(false, Scope::Group, false);
}

#[test]
fn arranged_group_without_ranges_keeps_uniform_layers() {
    compare(true, Scope::Group, false);
}

#[test]
fn fixed_object_applies_height_ranges() {
    compare(false, Scope::Independent, true);
}

#[test]
fn arranged_object_applies_height_ranges() {
    compare(true, Scope::Independent, true);
}

#[test]
fn fixed_group_applies_assembled_height_ranges() {
    compare(false, Scope::Group, true);
}

#[test]
fn arranged_group_applies_assembled_height_ranges() {
    compare(true, Scope::Group, true);
}

#[test]
fn fixed_group_does_not_inherit_member_height_ranges() {
    compare(false, Scope::Member, true);
}

#[test]
fn arranged_group_does_not_inherit_member_height_ranges() {
    compare(true, Scope::Member, true);
}

#[derive(Clone, Copy)]
enum Scope {
    Independent,
    Group,
    Member,
}

fn compare(need_arrange: bool, scope: Scope, with_range: bool) {
    let object = |x: i32| -> Value {
        json!({"path":"small.stl", "count":1, "filaments":[1], "pos_x":[x], "pos_y":[110]})
    };
    let objects = if matches!(scope, Scope::Independent) {
        vec![object(110)]
    } else {
        [100, 122]
            .into_iter()
            .map(|x| {
                let mut member = object(x);
                member["assemble_index"] = json!([7]);
                member
            })
            .collect()
    };
    let mut plate = json!({"plate_name":"RangeSettings", "objects":objects});
    if with_range {
        let ranges = json!([{"min_z":0.4,"max_z":0.8,"range_params":{"layer_height":"0.1"}}]);
        match scope {
            Scope::Group => {
                plate["assembled_params"] = json!([{"assemble_index":7,"height_ranges":ranges}]);
            }
            Scope::Independent | Scope::Member => plate["objects"][0]["height_ranges"] = ranges,
        }
    }
    let expected = if with_range && !matches!(scope, Scope::Member) {
        VARIABLE
    } else {
        UNIFORM
    };
    compare_plate_with_check(plate, need_arrange, |gcode, root| {
        let heights: Vec<_> = gcode
            .lines()
            .filter_map(|line| line.strip_prefix(";HEIGHT:"))
            .collect();
        assert_eq!(heights, expected, "{root:?}");
    });
}
