#![cfg(target_os = "linux")]
//! PrintObject order in the sequential clearance check (Print.cpp:896-1230).

use super::cli_random_differences::harness::{Case, compare};

#[test]
fn sequential_clearance_uses_print_object_order_like_native() {
    for fixture in ["scale.3mf", "rot30.3mf", "tall.3mf"] {
        let fixture = Box::leak(format!("sequential-clearance-order/{fixture}").into_boxed_str());
        let _ = compare(Case {
            label: "sequential-clearance-order",
            fixture,
            args: &["--slice", "0", "--outputdir", "out"],
            input: true,
        });
    }
}
