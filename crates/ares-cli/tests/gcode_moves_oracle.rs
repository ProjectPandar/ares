#[path = "support/gcode_moves_compare.rs"]
mod compare_support;

use compare_support::{RULES, compare};

#[test]
fn exact_move_ids_do_not_round_through_f32() {
    let mut expected = vec![vec!["0".to_owned(); RULES.len()]];
    expected[0][0] = "16777216".into();
    let mut actual = expected.clone();
    actual[0][0] = "16777217".into();
    let report = compare(&expected, &actual);
    assert_eq!(report.mismatches, 1);
    assert_eq!(
        report.diff,
        "move,field,oracle,ares,ulp\n0,gcode_id,16777216,16777217,\n"
    );
}
