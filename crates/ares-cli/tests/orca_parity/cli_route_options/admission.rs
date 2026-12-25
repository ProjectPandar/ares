use crate::runner::OrcaRunner;

use super::support::{
    SAVED_PRISM, SAVED_TWO_OBJ, case_root, compare_parity, saved_input, write_cube_stl,
    write_plain_3mf,
};

const ACTIONS: [(&str, &[&str]); 4] = [
    ("export-stl", &["--export-stl", "--outputdir", "out"]),
    ("export-stls", &["--export-stls", "out"]),
    ("info", &["--info"]),
    ("inspect-mesh", &["--inspect-mesh"]),
];

#[test]
fn print_override_admitted_across_export_stl_info_and_inspect_mesh() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved = saved_input(SAVED_PRISM);
    let root = case_root("plain-fixture");
    let plain = write_plain_3mf(&root, SAVED_PRISM);
    let override_opts = &["--layer-height", "0.16", "--wall-loops", "4"];

    for (label, action) in ACTIONS {
        compare_parity(
            &runner,
            &format!("saved-{label}-lh"),
            action,
            override_opts,
            std::slice::from_ref(&saved),
            0,
        );
        compare_parity(
            &runner,
            &format!("plain-{label}-lh"),
            action,
            override_opts,
            std::slice::from_ref(&plain),
            0,
        );
    }

    // Bogus positional `1` after `--inspect-mesh` with print/transform options
    // must reach Native's missing-file error (253), not clap exit 2.
    for (tag, opts) in [
        ("lh", &["--layer-height", "0.16"][..]),
        ("area", &["--printable-area", "0x0,250x0,250x250,0x250"][..]),
        ("rot", &["--rotate", "30"][..]),
        ("scale", &["--scale", "0.5"][..]),
    ] {
        compare_parity(
            &runner,
            &format!("inspect-mesh-positional-{tag}"),
            &["--inspect-mesh", "1"],
            opts,
            std::slice::from_ref(&saved),
            253,
        );
    }
}

#[test]
fn invalid_technology_and_config_values_match_native_across_routes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved = saved_input(SAVED_PRISM);

    for (label, action) in ACTIONS {
        compare_parity(
            &runner,
            &format!("{label}-sla"),
            action,
            &["--printer-technology", "SLA"],
            std::slice::from_ref(&saved),
            249,
        );
        compare_parity(
            &runner,
            &format!("{label}-nozzle-zero"),
            action,
            &["--nozzle-diameter", "0"],
            std::slice::from_ref(&saved),
            254,
        );
    }
}

#[test]
fn stl_export_admits_non_slicing_and_refresh_options() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved = saved_input(SAVED_TWO_OBJ);
    let root = case_root("stl-opts-fixtures");
    let plain = write_plain_3mf(&root, SAVED_PRISM);
    let cube = write_cube_stl(&root);

    for (action_label, action) in [
        ("export-stl", &["--export-stl", "--outputdir", "out"][..]),
        ("export-stls", &["--export-stls", "out"][..]),
    ] {
        for (opt_label, opts) in [
            ("timelapse", &["--enable-timelapse"][..]),
            ("stats", &["--export-statistics"][..]),
            ("mtcpp", &["--mtcpp", "10"][..]),
            ("load-defaultfila", &["--load-defaultfila"][..]),
            ("fmap", &["--filament-map", "1"][..]),
            ("fnmap", &["--filament-nozzle-map", "1"][..]),
            ("fvmap", &["--filament-volume-map", "1"][..]),
            ("uptodate", &["--uptodate"][..]),
        ] {
            compare_parity(
                &runner,
                &format!("saved-{action_label}-{opt_label}"),
                action,
                opts,
                std::slice::from_ref(&saved),
                0,
            );
        }
        compare_parity(
            &runner,
            &format!("plain-{action_label}-tl-upt"),
            action,
            &["--enable-timelapse", "--uptodate"],
            std::slice::from_ref(&plain),
            0,
        );
        compare_parity(
            &runner,
            &format!("stl-{action_label}-tl-upt"),
            action,
            &["--enable-timelapse", "--uptodate"],
            std::slice::from_ref(&cube),
            0,
        );
    }
}

#[test]
fn object_count_and_scale_refusals_match_native_across_routes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved = saved_input(SAVED_PRISM);

    for (label, action) in ACTIONS {
        for (opt_label, opts, code) in [
            ("rep1", &["--repetitions", "1"][..], 0),
            ("rep2", &["--repetitions", "2"][..], 254),
            ("skip0", &["--skip-objects", "0"][..], 0),
            ("clone2", &["--clone-objects", "2"][..], 254),
            ("scale0", &["--scale", "0"][..], 254),
        ] {
            compare_parity(
                &runner,
                &format!("{label}-{opt_label}"),
                action,
                opts,
                std::slice::from_ref(&saved),
                code,
            );
        }
    }
}
