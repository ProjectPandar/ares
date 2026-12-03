use serde_json::json;

use super::{check_loaded_slice, compare_loaded_rejection, component_structure::component_project};

#[test]
fn reports_ratio_errors_after_component_and_gradient_range_errors() {
    let input = component_project("1,3", |settings| {
        settings["filament_mixed_sublayer_ratios"][2] = json!("1, bad,1");
        settings["filament_mixed_gradient"][2] = json!("1");
        settings["filament_mixed_gradient_range"][2] = json!("0.20,1");
    });
    compare_loaded_rejection(
        "cartesian-ratio-with-component-gradient-errors",
        &input,
        concat!(
            "filament_mixed_components: slot 3: component 3 out of range (max physical filament index is 2)\n",
            "filament_mixed_gradient_range: slot 3: start and end ratios must be in (0, 1)\n",
            "filament_mixed_sublayer_ratios: slot 3: invalid ratio \" bad\"\n",
        ),
    );
}

macro_rules! ratio_rejections {
    ($($name:ident: $ratios:literal => $diagnostic:literal;)+) => {
        $(
            #[test]
            fn $name() {
                compare_loaded_rejection(
                    concat!("cartesian-", stringify!($name)),
                    &ratio_project($ratios),
                    concat!("filament_mixed_sublayer_ratios: slot 3: ", $diagnostic, "\n"),
                );
            }
        )+
    };
}

ratio_rejections! {
    leading_empty: ",1,1" => "empty ratio value";
    interior_empty: "1,,1" => "empty ratio value";
    second_trailing_comma: "1,1,," => "empty ratio value";
    invalid_token: "1, nope,1" => "invalid ratio \" nope\"";
    whitespace_only: "1, \t,1" => "invalid ratio \" \t\"";
    nonpositive_before_invalid: "0, nope" => "ratio must be positive (got 0)";
    invalid_before_nonpositive: " nope,0" => "invalid ratio \" nope\"";
    signed_exponent_zero: " -0e+99tail,1" => "ratio must be positive (got  -0e+99tail)";
    count_with_final_comma: "1," => "the ratio count must match the component count: expected 2, got 1";
    count_with_exponent: "+1e0tail" => "the ratio count must match the component count: expected 2, got 1";
    count_with_a_hexadecimal_ratio: "0x1p+1" => "the ratio count must match the component count: expected 2, got 1";
    negative_hexadecimal_ratio: "1,-0x1p+1" => "ratio must be positive (got -0x1p+1)";
    hexadecimal_zero_ratio: "1,-0x0p+1" => "ratio must be positive (got -0x0p+1)";
    hexadecimal_prefix_without_digits: "1,0x.p+1" => "ratio must be positive (got 0x.p+1)";
    negative_infinity_ratio: "1,-inf" => "ratio must be positive (got -inf)";
    nan_ratio: "1,nan" => "ratio must be positive (got nan)";
    nan_ratio_with_a_payload_and_suffix: "1,NaN(payload)tail" => "ratio must be positive (got NaN(payload)tail)";
}

#[test]
fn prints_with_a_trailing_ratio_comma() {
    check_ratio_wire("cartesian-trailing-comma-control", "1,1,", ";;1,1,");
}

#[test]
fn prints_with_a_decimal_prefix_ratio() {
    check_ratio_wire(
        "cartesian-exponent-prefix-control",
        " +.5e+0tail, .5",
        ";;\" +.5e+0tail, .5\"",
    );
}

#[test]
fn prints_with_an_incomplete_ratio_exponent() {
    check_ratio_wire("cartesian-incomplete-exponent-control", "1e,1", ";;1e,1");
}

#[test]
fn prints_with_a_hexadecimal_ratio() {
    check_ratio_wire("cartesian-hexadecimal-ratio", "1,0x1p+1", ";;1,0x1p+1");
}

#[test]
fn prints_with_a_hexadecimal_fraction_and_a_suffix() {
    check_ratio_wire(
        "cartesian-hexadecimal-fraction-ratio",
        "1, +0X.8p-1tail",
        ";;\"1, +0X.8p-1tail\"",
    );
}

#[test]
fn prints_with_a_hexadecimal_ratio_without_an_exponent() {
    check_ratio_wire("cartesian-hexadecimal-no-exponent", "1,0x1", ";;1,0x1");
}

#[test]
fn prints_with_an_incomplete_hexadecimal_ratio_exponent() {
    check_ratio_wire(
        "cartesian-hexadecimal-incomplete-exponent",
        "1,0x1p+",
        ";;1,0x1p+",
    );
}

fn ratio_project(ratios: &str) -> Vec<u8> {
    component_project("1,2", |settings| {
        settings["filament_mixed_sublayer_ratios"][2] = json!(ratios);
    })
}

fn check_ratio_wire(name: &str, ratios: &str, wire: &str) {
    let line = format!("; filament_mixed_sublayer_ratios = {wire}");
    check_loaded_slice(name, &ratio_project(ratios), None, |gcode| {
        assert!(gcode.lines().any(|actual| actual == line), "missing {line}");
    });
}
