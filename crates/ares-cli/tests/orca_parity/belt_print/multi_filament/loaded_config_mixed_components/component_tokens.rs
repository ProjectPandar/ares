use serde_json::json;

use super::{check_loaded_slice, compare_rejection, component_structure::component_project};

#[test]
fn interior_empty_before_dependent_errors() {
    let input = component_project("1,,2", |settings| {
        settings["filament_mixed_sublayer_ratios"][2] = json!("0");
        settings["filament_mixed_gradient"][2] = json!("1");
        settings["filament_mixed_gradient_range"][2] = json!("0.20,1");
    });
    compare_rejection(
        "cartesian-interior_empty_before_dependent_errors",
        &input,
        "slot 3: empty component index",
    );
}

// Independent cases let every Native comparison run even when Ares accepts several invalid lists.
macro_rules! rejections {
    ($($name:ident: $components:literal => $diagnostic:literal;)+) => {
        $(
            #[test]
            fn $name() {
                compare_rejection(
                    concat!("cartesian-", stringify!($name)),
                    &component_project($components, |_| {}),
                    concat!("slot 3: ", $diagnostic),
                );
            }
        )+
    };
}

rejections! {
    leading_empty: ",1,2" => "empty component index";
    second_trailing_comma: "1,2,," => "empty component index";
    single_with_trailing_comma: "1," => "at least 2 components required (got 1)";
}

rejections! {
    invalid_before_duplicate_and_empty: "1,1, nope,,0" => "invalid component index \" nope\"";
    whitespace_only_token: "1, \t,2" => "invalid component index \" \t\"";
    zero: "1,0,2" => "component index must be >= 1 (got 0)";
    nonpositive_prefix: "1, -02tail,2" => "component index must be >= 1 (got  -02tail)";
    long_positive_overflow: "1,9223372036854775808,2" => "invalid component index \"9223372036854775808\"";
    long_negative_overflow: "1,-9223372036854775809,2" => "invalid component index \"-9223372036854775809\"";
}

rejections! {
    prefix_reference: "1, +03tail" => "component 3 out of range (max physical filament index is 2)";
    u32_max: "1,4294967295" => "component 4294967295 out of range (max physical filament index is 2)";
    wrapped_u32_reference: "1,4294967299" => "component 3 out of range (max physical filament index is 2)";
    wrapped_u32_duplicate: "1,4294967297" => "duplicate component index 1";
    long_max_wrap: "1,9223372036854775807" => "component 4294967295 out of range (max physical filament index is 2)";
}

#[test]
fn trailing_comma_control() {
    check_component_wire("cartesian-trailing_comma_control", "1,2,", ";;1,2,");
}

#[test]
fn numeric_prefix_control() {
    check_component_wire(
        "cartesian-numeric_prefix_control",
        " +01tail, 2",
        ";;\" +01tail, 2\"",
    );
}

#[test]
fn plain_control() {
    check_component_wire("cartesian-plain_control", "1,2", ";;1,2");
}

fn check_component_wire(name: &str, components: &str, wire: &str) {
    let line = format!("; filament_mixed_components = {wire}");
    check_loaded_slice(
        name,
        &component_project(components, |_| {}),
        None,
        |gcode| {
            assert!(gcode.lines().any(|actual| actual == line), "missing {line}");
        },
    );
}
