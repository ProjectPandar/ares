use super::{FIXTURES, slice_pair};

fn assert_layer_two_heaters(case: &str, expected: &[&str]) {
    let input = std::fs::read(format!("{FIXTURES}/{case}.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair(case, &input, 0) else {
        return;
    };
    for gcode in [native.unwrap(), ares.unwrap()] {
        let layer_two = gcode.split(";LAYER_CHANGE").nth(2).unwrap();
        let temperatures: Vec<_> = layer_two
            .lines()
            .filter(|line| line.starts_with("M104 "))
            .map(|line| line.split(';').next().unwrap().trim_end())
            .collect();
        assert_eq!(temperatures, expected, "{case}");
    }
}

#[test]
fn parallel_layer_two_sets_distinct_physical_head_temperatures() {
    assert_layer_two_heaters("idex-copy-generated", &["M104 S198 T0", "M104 S213 T1"]);
}

#[test]
fn parallel_layer_two_applies_the_plate_head_map_even_at_unchanged_temperature() {
    assert_layer_two_heaters("idex-copy-head-map", &["M104 S198 T0", "M104 S198 T1"]);
}

#[test]
fn parallel_layer_two_skips_the_head_without_a_loaded_filament() {
    assert_layer_two_heaters("idex-copy-single-slot", &["M104 S198 T0"]);
}
