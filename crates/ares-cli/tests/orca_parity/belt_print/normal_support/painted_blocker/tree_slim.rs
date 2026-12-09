use super::tree_styles::{assert_blockers_reduce_support, assert_unpainted_support};

#[test]
fn prints_unpainted_tree_slim_support_on_one_belt_placement() {
    assert_unpainted_support("slim");
}

#[test]
fn painted_blockers_reduce_tree_slim_support_on_one_belt_placement() {
    assert_blockers_reduce_support("slim");
}
