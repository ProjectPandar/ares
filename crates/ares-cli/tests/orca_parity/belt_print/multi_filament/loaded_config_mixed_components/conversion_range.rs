use serde_json::json;

use super::{check_loaded_slice, compare_loaded_rejection, component_structure::component_project};

macro_rules! conversion_rejections {
    ($($name:ident: $ratios:literal => $diagnostic:literal;)+) => {
        $(
            #[test]
            fn $name() {
                compare_loaded_rejection(
                    concat!("cartesian-", stringify!($name)),
                    &ratio_project($ratios),
                    concat!(
                        "filament_mixed_sublayer_ratios: slot 3: invalid ratio \"",
                        $diagnostic,
                        "\"\n",
                    ),
                );
            }
        )+
    };
}

conversion_rejections! {
    rejects_positive_ratio_overflow: "1,1e309" => "1e309";
    rejects_negative_ratio_overflow: "1,-1e309" => "-1e309";
    rejects_ratio_underflow_to_zero: "1,1e-400" => "1e-400";
    rejects_ratio_subnormal_underflow: "1,1e-310" => "1e-310";
}

#[test]
fn prints_with_the_binary64_minimum_normal_ratio() {
    check_ratio_wire(
        "cartesian-min-normal",
        "1,2.2250738585072014e-308",
        ";;1,2.2250738585072014e-308",
    );
}

#[test]
fn prints_with_a_ratio_that_rounds_to_binary64_minimum_normal() {
    check_ratio_wire(
        "cartesian-below-min-normal",
        "1,2.2250738585072013e-308",
        ";;1,2.2250738585072013e-308",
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
