mod cases;
mod probe;
mod tokens;

#[test]
fn print_toggle_rules_match_the_real_probe() {
    let Some(probe) = probe::find_probe() else {
        eprintln!(
            "SKIPPED: real config-rules probe unavailable (build tools/config-rules-probe or set ARES_CONFIG_RULES_PROBE)"
        );
        return;
    };

    let (single_cases, skipped) = cases::single_option_cases();
    assert!(
        skipped.is_empty(),
        "options without an alternative value: {skipped:?}"
    );
    let default_cases = cases::default_cases();
    let v255_cases = cases::v255_cases();
    let random_count = std::env::var("ARES_CONFIG_RULES_RANDOM")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(5000);
    let random_cases = cases::random_cases(random_count);

    let mut failures = Vec::new();
    for (name, cases) in [
        ("default", default_cases.as_slice()),
        ("v2.5.5", v255_cases.as_slice()),
        ("single", single_cases.as_slice()),
        ("random", random_cases.as_slice()),
    ] {
        if let Err(error) = probe::check_cases(&probe, cases) {
            failures.push(format!("{name}: {error}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
