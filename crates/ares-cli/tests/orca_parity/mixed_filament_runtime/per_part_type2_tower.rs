use super::compare;

#[test]
fn per_part_gradient_prints_distinct_sublayers_with_type2_tower() {
    compare(
        "parts-type2-tower",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-type2-tower.3mf"),
        |gcode| {
            let (_, layer) = gcode.split_once(";Z:0.4\n").unwrap();
            let (layer, _) = layer.split_once(";LAYER_CHANGE\n").unwrap();
            let (lower, upper) = layer.split_once("\nT1\n").unwrap();
            assert!(lower.contains(";HEIGHT:0.2\n;TYPE:Prime tower\n"));
            assert!(lower.contains("; WIPE_TOWER_START\n"));
            for (pass, heights) in [
                (lower, ["0.165", "0.167586"]),
                (upper, ["0.035", "0.0324138"]),
            ] {
                for height in heights {
                    assert!(
                        pass.lines()
                            .any(|line| line.strip_prefix(";HEIGHT:") == Some(height))
                    );
                }
            }
        },
    );
}
