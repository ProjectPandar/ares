use super::run;

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../../../tests/parity/auto-brim-object-small-speed/",
            $name,
            ".3mf"
        ))
    };
}

#[test]
fn auto_brim_small_perimeter_percent_uses_object_outer_wall() {
    run(
        "auto-brim-small-perimeter-percent-",
        fixture!("perimeter-percent"),
        "95876c2bb6e3c37487d3d4ec5e8c7a5094413b9e092a2731077866ab070a73e0",
        true,
        None,
    );
}

#[test]
fn auto_brim_small_perimeter_value_is_absolute() {
    run(
        "auto-brim-small-perimeter-value-",
        fixture!("perimeter-value"),
        "1b7de242941a355dee07c11f9f5334ca05286844f350b2761e4d169ff1f501b8",
        true,
        None,
    );
}

#[test]
fn auto_brim_small_perimeter_percent_uses_object_outer_wall_override() {
    run(
        "auto-brim-small-perimeter-object-base-",
        fixture!("perimeter-object-base"),
        "aa439a7f858530d09e592b500221aebcc09528474c8b29b8c42bcfcb9c4f2e79",
        false,
        None,
    );
}

#[test]
fn auto_brim_small_support_percent_uses_object_support_speed() {
    run(
        "auto-brim-small-support-percent-",
        fixture!("support-percent"),
        "0946e78442bc933b143e1d02294847a6b6580245a49f0db9ba779c9a0430dc88",
        true,
        None,
    );
}

#[test]
fn auto_brim_small_support_value_is_absolute() {
    run(
        "auto-brim-small-support-value-",
        fixture!("support-value"),
        "98c1ffc65a8db1c6c76d6276c99765f05fec4a67d211cace0e90990727fa310a",
        true,
        None,
    );
}

#[test]
fn auto_brim_small_support_percent_uses_object_support_override() {
    run(
        "auto-brim-small-support-object-base-",
        fixture!("support-object-base"),
        "285f180e890fa34999031f12dd29ca4f2fd4fa43c08feca55a4015fa15dfc079",
        true,
        None,
    );
}

#[test]
fn auto_brim_small_speeds_on_project_are_ignored() {
    run(
        "auto-brim-project-small-speeds-",
        fixture!("project-values"),
        "b09f0ce3a0c7b88cc8272de66e322f05fa8b285577660b761f4d14b69a987270",
        true,
        None,
    );
}

#[test]
fn auto_brim_small_speeds_on_part_are_ignored() {
    run(
        "auto-brim-part-small-speeds-",
        fixture!("part-values"),
        "b01773cb088e7da511a72491c5708bd5d23952a5cc5661c18936b01315de4fe1",
        true,
        None,
    );
}

#[test]
fn auto_brim_small_speed_uses_petg_material_terms() {
    run(
        "auto-brim-petg-small-support-",
        fixture!("petg-support"),
        "f64f4251f9e5a5f422f1f93bd36f27c4f0188fd84dc6926800cc0455a1cd613d",
        true,
        None,
    );
}

#[test]
fn auto_brim_small_speeds_with_two_nozzle_variants() {
    run(
        "auto-brim-two-nozzles-small-support-",
        fixture!("two-nozzles-support"),
        "1bb95096d382419f3d4a3dafa4410e221456c6da15ac29b172e2ca5cdf535914",
        true,
        None,
    );
}

#[test]
fn auto_brim_small_speeds_on_two_objects() {
    run(
        "auto-brim-two-objects-small-speeds-",
        fixture!("two-objects"),
        "c72a63c03099dbf9b8e3ad82e1acfa9771adb0a8cac24d360d3f441448624b06",
        true,
        None,
    );
}
