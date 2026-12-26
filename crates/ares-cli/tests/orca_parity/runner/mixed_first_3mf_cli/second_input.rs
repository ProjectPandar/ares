use super::{Case, Fixture, OrcaRunner, fixtures::FIXED, repo_root, run_table};

/// Native checks the mixed slots after it has loaded every input
/// (`OrcaSlicer.cpp:1724-2002,4228-4242`).
#[test]
fn second_input_is_refused_before_the_orphan_mixed_slot() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved = repo_root().join(FIXED).display().to_string();
    let mut failures = Vec::new();
    for second in [
        "missing.stl",
        "damaged.stl",
        "filament.json",
        &saved,
        "@stl",
    ] {
        let cases = [
            ("info", &["--info"][..]),
            ("slice", &["--slice", "0"]),
            ("export_stl", &["--export-stl"]),
            ("export_settings", &["--export-settings", "out/set.json"]),
        ]
        .map(|(label, action)| Case {
            label,
            fixture: Fixture::Orphan,
            args: [action, &["--outputdir", "out", "@3mf", second]]
                .concat()
                .into_iter()
                .map(String::from)
                .collect(),
        });
        let failed = run_table(&runner, &cases);
        failures.extend(
            failed
                .into_iter()
                .map(|failure| format!("{second}: {failure}")),
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
