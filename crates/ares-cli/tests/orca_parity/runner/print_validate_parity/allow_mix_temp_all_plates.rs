use crate::runner::repo_root;

use super::compare_cli_run;

#[test]
fn allow_mix_temp_slice_all_plates_matches_native() {
    let input = repo_root().join("tests/parity/validation/allow-mix-temp/mixed.3mf");
    let input = input.to_str().unwrap();
    compare_cli_run(
        "allow-mix-temp-s0-",
        &[
            "--allow-mix-temp",
            "--slice",
            "0",
            "--outputdir",
            "out",
            input,
        ],
        0,
        true,
    );
}

#[test]
fn allow_mix_temp_slice_all_plates_export_3mf_matches_native() {
    let input = repo_root().join("tests/parity/validation/allow-mix-temp/mixed.3mf");
    let input = input.to_str().unwrap();
    compare_cli_run(
        "allow-mix-temp-export3mf-",
        &[
            "--allow-mix-temp",
            "--slice",
            "0",
            "--export-3mf",
            "out.3mf",
            "--outputdir",
            "out",
            input,
        ],
        0,
        false,
    );
}
