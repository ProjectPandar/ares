use super::{comparator, resaved};

fn compare(fixture: &str) {
    resaved::compare_archives(fixture, &["--slice", "1"], comparator::compare_members);
}

#[test]
fn quarter_turn_preserves_the_exclusion_outline() {
    compare("validation/exclude-outline-jitter.3mf");
}

#[test]
fn quarter_turn_preserves_the_bridge_source() {
    compare("validation/k3m-bridge-over-infill-filament.3mf");
}

#[test]
fn quarter_turn_preserves_the_single_nozzle_source() {
    compare("validation/semm-m104-k3m.3mf");
}
