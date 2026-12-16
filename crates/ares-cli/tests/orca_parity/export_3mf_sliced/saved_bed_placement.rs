use super::{comparator::compare_members, resaved::compare_archives};

const MK4: &str = "adaptive-cubic-bodies/mk4-stock.3mf";
const BY_OBJECT: &str = "filament-group-sequential/by-object.3mf";
const LARGER_BED: &str = "0x0,350x0,350x320,0x320";

#[test]
fn bed_growth_translates_the_model_and_wipe_tower_anchor() {
    compare_archives(
        MK4,
        &[
            "--slice",
            "1",
            "--printable-area",
            "0x0,375x0,375x315,0x315",
        ],
        compare_members,
    );
}

#[test]
fn bed_reduction_recenters_the_saved_model() {
    compare_archives(
        MK4,
        &[
            "--slice",
            "1",
            "--printable-area",
            "0x0,220x0,220x190,0x190",
        ],
        compare_members,
    );
}

#[test]
fn changed_exclusion_moves_the_saved_model() {
    compare_archives(
        "adaptive-cubic-bodies/x1c-stock.3mf",
        &["--slice", "1", "--bed-exclude-area", "0x0,27x0,27x42,0x42"],
        compare_members,
    );
}

#[test]
fn bed_growth_suppresses_sequential_clearance_packing() {
    compare_archives(
        BY_OBJECT,
        &["--slice", "1", "--printable-area", LARGER_BED],
        compare_members,
    );
}

#[test]
fn forced_packing_follows_bed_growth() {
    compare_archives(
        BY_OBJECT,
        &[
            "--slice",
            "1",
            "--printable-area",
            LARGER_BED,
            "--arrange",
            "1",
        ],
        compare_members,
    );
}

#[test]
fn bed_growth_also_translates_the_unprintable_mesh_owner() {
    super::resaved::compare(
        "shared-mesh-centering/unassigned-owner.3mf",
        "1",
        &["--printable-area", LARGER_BED],
        "3D/3dmodel.model",
        |native, ares| assert_eq!(native, ares),
    );
}
