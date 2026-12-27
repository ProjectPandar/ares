use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const SLICED: &[u8] = include_bytes!("../../../../tests/parity/saved-sliced-painted/color.3mf");
const TINY: &[u8] = include_bytes!("../../../../tests/parity/convert-unit-inputs/tiny.3mf");

#[test]
fn saved_classification_without_model_settings_matches_native() {
    let Some(runner) = Runner::from_env("s9-saved-classification") else {
        return;
    };
    let simple = replace_members(SIMPLE, &[("Metadata/model_settings.config", None)]);
    for (label, input, args) in [
        ("simple-no-settings-info", simple.clone(), vec!["--info"]),
        (
            "simple-no-settings-3mf",
            simple.clone(),
            vec!["--export-3mf", "out.3mf"],
        ),
        (
            "simple-no-settings-stl",
            simple,
            vec!["--outputdir", "out", "--arrange", "0", "--export-stl"],
        ),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &args, |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
    let (native, _) = compare(
        &runner,
        "bbl-plain-root-model-export",
        ("tiny.3mf", TINY),
        &["--export-3mf", "out.3mf"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
    let sliced = replace_members(SLICED, &[("Metadata/model_settings.config", None)]);
    for (label, args) in [
        ("sliced-no-settings-3mf", vec!["--export-3mf", "out.3mf"]),
        (
            "sliced-no-settings-stl",
            vec!["--outputdir", "out", "--arrange", "0", "--export-stl"],
        ),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &sliced), &args, |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}
