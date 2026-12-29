use super::common::*;
#[test]
fn small_support_perimeter_options_are_object_and_per_variant_in_saved_projects() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = Case::new("small-support", &["BBL", "OrcaFilamentLibrary"]);
    let input = patch_project_settings(
        &repo_root().join("tests/parity/bbl-type1-tower/disabled.3mf"),
        |_| {},
    );
    fs::write(case.root.join("input.3mf"), &input).unwrap();
    let argv = vec![
        arg("--datadir"),
        case.data.clone().into(),
        arg("--slice"),
        arg("0"),
        arg("--export-3mf"),
        arg("out.3mf"),
        arg("--outputdir"),
        arg("out"),
        case.root.join("input.3mf").into(),
    ];
    let success = case.run_both(&runner, &argv);
    assert!(success, "{:?}", case.root);
    let native = read_project_settings(&case.root.join("native/cwd/out/out.3mf"));
    let ares = read_project_settings(&case.root.join("ares/cwd/out/out.3mf"));
    for key in [
        "small_support_perimeter_speed",
        "small_support_perimeter_threshold",
    ] {
        assert_eq!(ares.get(key), native.get(key), "{key}; {:?}", case.root);
        assert!(native.get(key).is_some(), "{key} missing; {:?}", case.root);
    }
}
