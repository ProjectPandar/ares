use super::{SnugPaint, paint_snug, single_placement};
use crate::object_emission_cases::belt_print;

#[test]
fn prints_painted_enforcer_with_support_disabled_and_enforced_layers() {
    let project = single_placement(&[
        ("support_style", "snug"),
        ("enable_support", "0"),
        ("enforce_support_layers", "2"),
    ]);
    let painted = paint_snug(&project, SnugPaint::Enforcer);
    belt_print::compare_project_with_native("belt-painted-enforcer-enforced", painted, |native| {
        assert!(native.contains(";TYPE:Support"));
    });
}
