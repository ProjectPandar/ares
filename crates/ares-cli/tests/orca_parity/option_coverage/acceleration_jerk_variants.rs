//! PrintConfig.cpp:10127-10146 and GCode.cpp:9277-9293: every acceleration
//! and jerk option in print_options_with_variant must retain its selected
//! variant vector before motion emission.

use crate::runner::application;

const INPUT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/acceleration-jerk-variants/endpoint-contact.3mf"
));
const INPUT_SHA256: &str = "b1c6d193f0b990473cc857fdbde50a4ddfc7a739aff30bf3ce3810529a0e9529";

fn line_for_key(output: &str, key: &str) -> Option<String> {
    let prefix = format!("; {key} = ");
    let lines = output
        .lines()
        .filter(|line| line.starts_with(&prefix))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 1, "expected one config line for {key}");
    lines.into_iter().next()
}

fn assert_key_matches_native(key: &str) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(crate::runner::native_api_cli::sha(INPUT), INPUT_SHA256);
    let case = crate::runner::native_api_cli::NativeCase::slice(
        &runner,
        INPUT,
        &format!("acceleration-jerk-variant-{key}-"),
    );
    let native_line = line_for_key(&case.native, key).unwrap();
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            INPUT,
            ares_core::GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            None,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ))
        .unwrap();
    let api_line = line_for_key(std::str::from_utf8(&api).unwrap(), key);
    assert_eq!(
        api_line,
        Some(native_line.clone()),
        "{key}: API config line differs from Native: native={native_line:?} api={api_line:?}"
    );
    let cli_path = case.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    assert!(cli.status.success(), "{key}: CLI failed");
    let cli_bytes = std::fs::read(cli_path).unwrap();
    let cli_line = line_for_key(std::str::from_utf8(&cli_bytes).unwrap(), key);
    assert_eq!(
        cli_line,
        Some(native_line.clone()),
        "{key}: CLI config line differs from Native: native={native_line:?} cli={cli_line:?}"
    );
}

macro_rules! key_test {
    ($name:ident, $key:literal) => {
        #[test]
        fn $name() {
            assert_key_matches_native($key);
        }
    };
}

key_test!(default_acceleration_matches_native, "default_acceleration");
key_test!(bridge_acceleration_matches_native, "bridge_acceleration");
key_test!(travel_acceleration_matches_native, "travel_acceleration");
key_test!(
    initial_layer_travel_acceleration_matches_native,
    "initial_layer_travel_acceleration"
);
key_test!(
    initial_layer_acceleration_matches_native,
    "initial_layer_acceleration"
);
key_test!(
    outer_wall_acceleration_matches_native,
    "outer_wall_acceleration"
);
key_test!(
    inner_wall_acceleration_matches_native,
    "inner_wall_acceleration"
);
key_test!(
    sparse_infill_acceleration_matches_native,
    "sparse_infill_acceleration"
);
key_test!(
    internal_solid_infill_acceleration_matches_native,
    "internal_solid_infill_acceleration"
);
key_test!(
    top_surface_acceleration_matches_native,
    "top_surface_acceleration"
);
key_test!(default_jerk_matches_native, "default_jerk");
key_test!(outer_wall_jerk_matches_native, "outer_wall_jerk");
key_test!(inner_wall_jerk_matches_native, "inner_wall_jerk");
key_test!(infill_jerk_matches_native, "infill_jerk");
key_test!(top_surface_jerk_matches_native, "top_surface_jerk");
key_test!(initial_layer_jerk_matches_native, "initial_layer_jerk");
key_test!(travel_jerk_matches_native, "travel_jerk");

const MK4_STOCK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf"
));
const MK4_STOCK_SHA256: &str = "6f46e288bcfca5a18be1e44fab089ac2cbac70542c6ee173ad5492bc19084814";
const X1C_STOCK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf"
));
const X1C_STOCK_SHA256: &str = "8c7a15c59f621035d65d6b513df0248c7ea669f5bb5aa524a7ddda7a4df15fe2";

fn compare_negative_initial_layer_travel_acceleration(
    input: &[u8],
    sha256: &str,
    label: &str,
    value: &str,
) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(crate::runner::native_api_cli::sha(input), sha256);
    let options = ["--initial-layer-travel-acceleration", value];
    let case = crate::runner::native_api_cli::NativeCase::slice_live_with_args(
        &runner,
        input,
        &format!("initial-layer-travel-acceleration-{label}-"),
        &options,
    );
    let output_dir = case.root.join("ares-out");
    std::fs::create_dir(&output_dir).unwrap();
    let cli = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .arg("--slice")
        .arg("1")
        .arg("--outputdir")
        .arg(&output_dir)
        .args(options)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    std::fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    std::fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "Ares {label}: {cli:?}");
    let ares = std::fs::read(output_dir.join("plate_1.gcode")).unwrap();
    crate::golden::compare_ordered_bytes_generator_only(case.native.as_bytes(), &ares)
        .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}

fn check_negative_values(input: &[u8], sha256: &str, label: &str) {
    for (name, value) in [
        ("minus-one", "-1"),
        ("minus-0.1pct", "-0.1%"),
        ("minus-1pct", "-1%"),
        ("minus-1.5", "-1.5"),
        ("minus-0.123pct", "-0.123%"),
        ("minus-0.5", "-0.5"),
    ] {
        compare_negative_initial_layer_travel_acceleration(
            input,
            sha256,
            &format!("{label}-{name}"),
            value,
        );
    }
}

#[test]
fn negative_initial_layer_travel_acceleration_x1c_matches_native() {
    check_negative_values(X1C_STOCK, X1C_STOCK_SHA256, "x1c");
}

#[test]
fn negative_initial_layer_travel_acceleration_mk4_matches_native() {
    check_negative_values(MK4_STOCK, MK4_STOCK_SHA256, "mk4");
}
