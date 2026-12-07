use super::{assert_arranged_like_native, settings};

#[test]
fn arrange_hull_retains_the_seed_when_hull_construction_fails() {
    assert_arranged_like_native(
        "arrange-hull-duplicate-minimal",
        "tests/parity/arrange-hull/duplicate-minimal.3mf",
        &[],
        settings(false, false),
    );
}

#[test]
fn arrange_hull_projects_mirror_repaired_vertices() {
    assert_arranged_like_native(
        "arrange-hull-mirror-minimal",
        "tests/parity/arrange-hull/mirror-minimal.3mf",
        &[],
        settings(false, false),
    );
}

#[test]
fn arrange_hull_preserves_duplicate_original_placement() {
    assert_arranged_like_native(
        "arrange-hull-duplicate-original",
        "tests/parity/arrange-hull/duplicate-original.3mf",
        &[],
        settings(false, false),
    );
}
