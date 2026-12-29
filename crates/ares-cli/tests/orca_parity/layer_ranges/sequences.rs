#![allow(clippy::excessive_nesting)]
use serde_json::{Value, json};

pub(super) fn sequences() -> Vec<Value> {
    let mut out = Vec::new();
    let min_heights = json!([0.05, 0.1, 0.2]);
    let max_heights = json!([0.3, 0.0, 0.5]);
    let nozzles = json!([0.4, 0.6, 0.8]);
    let printer = json!({
        "min_layer_height": min_heights,
        "max_layer_height": max_heights,
        "nozzle_diameter": nozzles,
    });
    let parse_ops = [
        ("-1", "0.5"),
        ("abc", "0.5"),
        ("1,5", "0.5"),
        (".", "0.5"),
        ("0.25", "0.5"),
        ("", "0.5"),
    ];
    for (text, valid) in parse_ops {
        out.push(json!({
            "printer": printer,
            "ranges": [],
            "ops": [{"op": "parse", "text": text, "valid": valid}],
        }));
    }
    // Fixed boundary cases: equal keys, overlaps, split limits, own extruder, copy/paste.
    let cases: Vec<(&str, Value, Value)> = vec![
        (
            "split_old_extruder",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}},{"min":2,"max":6,"options":{"layer_height":0.3,"extruder":2}}]),
            json!([{"op":"add_after_current","range":[0,2]}]),
        ),
        (
            "split_narrow_old",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}},{"min":2,"max":2.1498,"options":{"layer_height":0.3,"extruder":2}}]),
            json!([{"op":"add_after_current","range":[0,2]}]),
        ),
        (
            "split_narrow_new",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}},{"min":2,"max":2.1502,"options":{"layer_height":0.3,"extruder":2}}]),
            json!([{"op":"add_after_current","range":[0,2]}]),
        ),
        (
            "split_narrow_middle",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}},{"min":2,"max":2.25,"options":{"layer_height":0.3,"extruder":2}}]),
            json!([{"op":"add_after_current","range":[0,2]}]),
        ),
        (
            "gap_narrow",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}},{"min":2.0498,"max":4,"options":{"layer_height":0.3,"extruder":0}}]),
            json!([{"op":"add_after_current","range":[0,2]}]),
        ),
        (
            "gap_wide",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}},{"min":2.0502,"max":4,"options":{"layer_height":0.3,"extruder":0}}]),
            json!([{"op":"add_after_current","range":[0,2]}]),
        ),
        (
            "overlap",
            json!([{"min":0,"max":3,"options":{"layer_height":0.2,"extruder":0}},{"min":2,"max":4,"options":{"layer_height":0.3,"extruder":0}}]),
            json!([{"op":"add_after_current","range":[0,3]}]),
        ),
        (
            "equal_key_overwrite",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}},{"min":2,"max":4,"options":{"layer_height":0.3,"extruder":0}}]),
            json!([{"op":"edit_bounds","range":[0,2],"new":[2,4],"selection":"layer"}]),
        ),
        (
            "copy_paste",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}},{"min":2,"max":4,"options":{"layer_height":0.3,"extruder":0}}]),
            json!([{"op":"copy","selection":"root","range":[0,2]},{"op":"paste"}]),
        ),
        (
            "copy_one_paste",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}},{"min":2,"max":4,"options":{"layer_height":0.3,"extruder":0}}]),
            json!([{"op":"copy","selection":"layer","range":[0,2]},{"op":"edit_bounds","range":[0,2],"new":[4,6],"selection":"layer"},{"op":"paste"}]),
        ),
        (
            "delete_all",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}}]),
            json!([{"op":"delete_all"}]),
        ),
        (
            "layers_editing_empty",
            json!([]),
            json!([{"op":"layers_editing"}]),
        ),
        (
            "layers_editing_existing",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":0}}]),
            json!([{"op":"layers_editing"}]),
        ),
        (
            "edit_height_limits",
            json!([{"min":0,"max":2,"options":{"layer_height":0.2,"extruder":2}}]),
            json!([{"op":"edit_height","range":[0,2],"height":0.3},{"op":"edit_height","range":[0,2],"height":0.5},{"op":"edit_height","range":[0,2],"height":0.6},{"op":"edit_height","range":[0,2],"height":0.0}]),
        ),
    ];
    for (name, ranges, ops) in cases {
        out.push(json!({
            "printer": printer,
            "global_layer_height": 0.2,
            "ranges": ranges,
            "ops": ops,
            "name": name,
        }));
    }
    // Deterministic random operation sequences.
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next = |bound: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % bound
    };
    let min_heights = [0.05, 0.1, 0.2];
    let min_height = |extruder: i32| min_heights[(extruder - 1).max(0) as usize];
    let sort_keys = |keys: &mut Vec<(f64, f64, i32)>| {
        keys.sort_by(|left, right| {
            left.0
                .partial_cmp(&right.0)
                .unwrap()
                .then_with(|| left.1.partial_cmp(&right.1).unwrap())
        });
    };
    let assign = |keys: &mut Vec<(f64, f64, i32)>, key: (f64, f64, i32)| {
        if let Some(existing) = keys
            .iter_mut()
            .find(|item| item.0 == key.0 && item.1 == key.1)
        {
            existing.2 = key.2;
        } else {
            keys.push(key);
        }
        sort_keys(keys);
    };
    for _ in 0..80 {
        let mut ranges = Vec::new();
        let mut keys = Vec::new();
        let count = next(4);
        let mut z = 0.0;
        for index in 0..count {
            let width = 0.5 + (next(60) as f64) / 10.0;
            let min = z;
            let max = min + width;
            z = max - ((next(3) as f64) * 0.2);
            let extruder = next(4) as i32;
            keys.push((min, max, extruder));
            ranges.push(json!({
                "min": min,
                "max": max,
                "options": {"layer_height": 0.2 + 0.05 * index as f64, "extruder": extruder},
            }));
        }
        let mut ops = Vec::new();
        let mut clipboard: Vec<(f64, f64, i32)> = Vec::new();
        let op_count = 3 + next(6);
        for _ in 0..op_count {
            if keys.is_empty() {
                if next(3) == 0 {
                    ops.push(json!({"op":"layers_editing"}));
                    keys.push((0.0, 2.0, 0));
                } else {
                    let text = ["-1", "abc", "1,5", ".", "0.25", ""][next(6) as usize];
                    ops.push(json!({"op":"parse","text":text,"valid":"0.5"}));
                }
                continue;
            }
            let index = next(keys.len() as u64) as usize;
            let (min, max, extruder) = keys[index];
            match next(7) {
                0 => {
                    ops.push(json!({"op":"add_after_current","range":[min,max]}));
                    if index + 1 == keys.len() {
                        assign(&mut keys, (max, max + 2.0, 0));
                    } else {
                        let next_key = keys[index + 1];
                        if max <= next_key.0 {
                            if max == next_key.0 {
                                let delta = next_key.1 - next_key.0;
                                let old_min = min_height(next_key.2);
                                let new_min = min_height(0);
                                if delta >= old_min + new_min - 1e-4 {
                                    let middle = if new_min > 0.5 * delta {
                                        next_key.1 - new_min
                                    } else {
                                        next_key.0 + old_min.max(0.5 * delta)
                                    };
                                    keys[index + 1] = (middle, next_key.1, next_key.2);
                                    assign(&mut keys, (max, middle, 0));
                                }
                            } else if next_key.0 - max >= min_height(0) - 1e-4 {
                                assign(&mut keys, (max, next_key.0, 0));
                            }
                        }
                    }
                }
                1 => {
                    let new_min = (next(60) as f64) / 10.0 - 1.0;
                    let new_max = new_min + 0.25 + (next(60) as f64) / 10.0;
                    ops.push(json!({"op":"edit_bounds","range":[min,max],"new":[new_min,new_max],"selection":"layer","dont_update_ui":next(2)==0}));
                    keys.remove(index);
                    assign(&mut keys, (new_min, new_max, extruder));
                }
                2 => ops.push(
                    json!({"op":"edit_height","range":[min,max],"height":(next(15) as f64) / 20.0}),
                ),
                3 => {
                    ops.push(json!({"op":"delete","range":[min,max],"selection":"layer"}));
                    keys.remove(index);
                }
                4 => {
                    let root = next(2) == 0;
                    ops.push(json!({"op":"copy","selection":if root {"root"} else {"layer"},"range":[min,max]}));
                    if root {
                        clipboard = keys.clone();
                    } else if let Some(existing) = clipboard
                        .iter_mut()
                        .find(|item| item.0 == min && item.1 == max)
                    {
                        existing.2 = extruder;
                    } else {
                        clipboard.push((min, max, extruder));
                    }
                }
                5 => {
                    ops.push(json!({"op":"paste"}));
                    for key in &clipboard {
                        assign(&mut keys, *key);
                    }
                }
                _ => {
                    let text = ["-1", "abc", "1,5", ".", "0.25", ""][next(6) as usize];
                    ops.push(json!({"op":"parse","text":text,"valid":"0.5"}));
                }
            }
        }
        out.push(json!({
            "printer": printer,
            "global_layer_height": 0.2,
            "ranges": ranges,
            "ops": ops,
        }));
    }
    out
}
