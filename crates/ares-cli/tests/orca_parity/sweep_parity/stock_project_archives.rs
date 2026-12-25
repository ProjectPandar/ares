use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

/// The stock projects use four filaments.
fn argv(model: &str) -> [OsString; 9] {
    let resources = repo_root().join("OrcaSlicer/resources");
    let profiles = resources.join("profiles");
    let [machine, process, filament] = super::K1;
    let filament = profiles.join(filament);
    [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!(
            "{};{}",
            profiles.join(machine).display(),
            profiles.join(process).display()
        )
        .into(),
        "--load-filaments".into(),
        [filament.to_str().unwrap(); 4].join(";").into(),
        resources.join("handy_models").join(model).into_os_string(),
    ]
}

#[test]
fn stock_project_with_directory_entries_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = super::temp_root("sweep-stock-badge-project-");
    super::compare_slice(&runner, &root, &argv("OrcaBadge.3mf"));
}

#[test]
fn stock_sliced_project_with_directory_entries_is_refused_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = super::temp_root("sweep-stock-sliced-project-");
    super::compare_refusal(&runner, &root, &argv("OrcaSliced.3mf"), 155);
}
