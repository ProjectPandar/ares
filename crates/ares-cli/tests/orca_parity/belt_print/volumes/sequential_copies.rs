use super::{placement, stock_multipart_slots::uses_only_slot};

#[test]
fn prints_both_copies_by_object_using_only_the_second_slot() {
    compare_by_object(
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-by-object-slot2.3mf"
        ),
        Some(1),
    );
}

#[test]
fn prints_both_copies_by_object_using_only_the_first_slot() {
    compare_by_object(
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-by-object-slot1.3mf"
        ),
        Some(0),
    );
}

#[test]
fn prints_both_copies_by_object_with_one_slot() {
    compare_by_object(
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-by-object-one-slot.3mf"
        ),
        None,
    );
}

#[test]
fn prints_both_copies_by_layer_using_only_the_second_slot() {
    let project = include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-by-layer-slot2.3mf"
    );
    placement::compare(project, "belt-sequential-copies-", |native| {
        uses_only_slot(native, 1, 2);
        assert_eq!(native.matches(";LAYER_CHANGE").count(), 62);
    });
}

fn compare_by_object(project: &[u8], selected_tool: Option<usize>) {
    placement::compare(project, "belt-sequential-copies-", |native| {
        if let Some(tool) = selected_tool {
            uses_only_slot(native, tool, 2);
        } else {
            assert!(!native.lines().any(|line| line.starts_with('T')));
            let usage = native
                .lines()
                .find_map(|line| line.strip_prefix("; filament used [mm] = "))
                .unwrap();
            assert!(usage.parse::<f64>().unwrap() > 0.0);
        }
        assert_eq!(native.matches(";LAYER_CHANGE").count(), 124);
        let mut visits = native
            .lines()
            .filter(|line| line.starts_with("; printing object "))
            .collect::<Vec<_>>();
        visits.dedup();
        assert_eq!(visits.len(), 2);
    });
}
