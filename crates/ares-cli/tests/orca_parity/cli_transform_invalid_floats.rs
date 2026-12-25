#![cfg(target_os = "linux")]

use super::transform_convert_unit::{Case, compare_cases};
use super::transform_fixtures::box_stl;

#[test]
fn transform_nonfinite_float_arguments_match_native() {
    let stl = box_stl(1.5);
    let mut cases = Vec::new();
    for option in ["rotate", "rotate-x", "rotate-y", "scale"] {
        for value in ["nan", "inf", "-inf"] {
            cases.push(Case {
                name: format!("{option}-{value}"),
                args: vec!["--info".to_owned(), format!("--{option}"), value.to_owned()],
                inputs: vec![("box15.stl".to_owned(), stl.clone())],
                presets: false,
            });
        }
    }
    compare_cases(&cases);
}
