use super::{compare_case, compare_case_result_only, compare_case_without_stdout};

#[test]
fn single_3mf_transform_admission_rows_match_native() {
    for input in ["saved.3mf", "rotated-two-cubes.3mf"] {
        for flags in [
            &[
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--uptodate",
                "--scale",
                "20",
            ][..],
            &["--info", "--scale", "20"],
            &["--info", "--rotate", "30"],
            &["--info", "--rotate-x", "90"],
        ] {
            compare_case(
                &format!("transform-{input}-{}", flags.join("_")),
                &[input],
                flags,
                false,
            );
        }
    }
    for input in ["tiny.3mf", "saved.3mf"] {
        for flags in [
            &["--info", "--scale", "20"][..],
            &["--info", "--rotate", "30"],
            &["--info", "--rotate-x", "90"],
        ] {
            compare_case(
                &format!("info-{input}-{}", flags.join("_")),
                &[input],
                flags,
                false,
            );
        }
    }
}

#[test]
fn obj_orientation_and_convert_unit_rows_match_native() {
    for flags in [
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--outputdir",
            "out",
            "--orient",
            "1",
        ][..],
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--outputdir",
            "out",
            "--orient",
            "1",
            "--convert-unit",
        ],
    ] {
        compare_case_without_stdout(
            &format!("obj-orient-{}", flags.join("_")),
            &["inch.obj"],
            flags,
            true,
        );
    }
}

#[test]
fn plain_3mf_scaled_arrange_failure_matches_native() {
    compare_case(
        "plain-bbl-scale-arrange",
        &["tiny.3mf"],
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--outputdir",
            "out",
            "--convert-unit",
            "--scale",
            "20",
        ],
        true,
    );
}

#[test]
fn plain_3mf_repetitions_print_single_copy_like_native() {
    for (label, flags) in [
        (
            "plain-repetitions-2",
            &["--slice", "1", "--outputdir", "out", "--repetitions", "2"][..],
        ),
        (
            "plain-repetitions-3-scale-3",
            &[
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--scale",
                "3",
                "--repetitions",
                "3",
            ],
        ),
    ] {
        compare_case(label, &["tiny.3mf"], flags, true);
    }
}

#[test]
fn repetitions_controls_match_native() {
    compare_case(
        "direct-stl-repetitions-control",
        &["inch.stl"],
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--outputdir",
            "out",
            "--repetitions",
            "2",
        ],
        true,
    );
    compare_case_result_only(
        "saved-project-repetitions-control",
        &["saved.3mf"],
        &["--slice", "1", "--outputdir", "out", "--repetitions", "2"],
        true,
    );
}
