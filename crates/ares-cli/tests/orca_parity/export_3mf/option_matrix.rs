//! Every `--export-3mf` option across STL, plain 3MF and saved 3MF, unsliced
//! and sliced. Equal cells compare with Native; six deferred refusal cells are
//! listed in the review report instead of asserted here.
use std::fs;
use std::path::Path;

use super::super::OrcaRunner;
use super::plain_multi_support::{export, matches_native, presets};
use crate::case_support::export_3mf_sliced::compare_sliced_archives;
use crate::native_wall_clock::result_comparison_bytes;
use crate::runner::repo_root;

#[derive(Clone, Copy, Debug)]
enum MatrixOption {
    Slice,
    Outputdir,
    LoadFilaments,
    Arrange,
    ConvertUnit,
    Orient,
    MinSave,
    LoadDefaultFila,
    EnableTimelapse,
    ExportStatistics,
}

#[derive(Clone, Copy, Debug)]
enum Input {
    Stl,
    Plain,
    Saved,
}

macro_rules! matrix_cases {
    ($($name:ident => ($option:expr, $input:expr, $sliced:expr);)*) => {
        $(
            #[test]
            fn $name() {
                run_option_case(stringify!($name), $option, $input, $sliced);
            }
        )*
    };
}

matrix_cases! {
    matrix_slice_stl_unsliced => (MatrixOption::Slice, Input::Stl, false);
    matrix_slice_stl_sliced => (MatrixOption::Slice, Input::Stl, true);
    matrix_slice_plain_unsliced => (MatrixOption::Slice, Input::Plain, false);
    matrix_slice_plain_sliced => (MatrixOption::Slice, Input::Plain, true);
    matrix_slice_saved_unsliced => (MatrixOption::Slice, Input::Saved, false);
    matrix_slice_saved_sliced => (MatrixOption::Slice, Input::Saved, true);
    matrix_outputdir_stl_unsliced => (MatrixOption::Outputdir, Input::Stl, false);
    matrix_outputdir_stl_sliced => (MatrixOption::Outputdir, Input::Stl, true);
    matrix_outputdir_plain_unsliced => (MatrixOption::Outputdir, Input::Plain, false);
    matrix_outputdir_plain_sliced => (MatrixOption::Outputdir, Input::Plain, true);
    matrix_outputdir_saved_unsliced => (MatrixOption::Outputdir, Input::Saved, false);
    matrix_outputdir_saved_sliced => (MatrixOption::Outputdir, Input::Saved, true);
    matrix_load_filaments_stl_unsliced => (MatrixOption::LoadFilaments, Input::Stl, false);
    matrix_load_filaments_stl_sliced => (MatrixOption::LoadFilaments, Input::Stl, true);
    matrix_load_filaments_plain_unsliced => (MatrixOption::LoadFilaments, Input::Plain, false);
    matrix_load_filaments_plain_sliced => (MatrixOption::LoadFilaments, Input::Plain, true);
    matrix_load_filaments_saved_unsliced => (MatrixOption::LoadFilaments, Input::Saved, false);
    matrix_load_filaments_saved_sliced => (MatrixOption::LoadFilaments, Input::Saved, true);
    matrix_arrange_stl_unsliced => (MatrixOption::Arrange, Input::Stl, false);
    matrix_arrange_stl_sliced => (MatrixOption::Arrange, Input::Stl, true);
    matrix_arrange_plain_unsliced => (MatrixOption::Arrange, Input::Plain, false);
    matrix_arrange_plain_sliced => (MatrixOption::Arrange, Input::Plain, true);
    matrix_arrange_saved_unsliced => (MatrixOption::Arrange, Input::Saved, false);
    matrix_arrange_saved_sliced => (MatrixOption::Arrange, Input::Saved, true);
    matrix_convert_unit_stl_unsliced => (MatrixOption::ConvertUnit, Input::Stl, false);
    matrix_convert_unit_stl_sliced => (MatrixOption::ConvertUnit, Input::Stl, true);
    matrix_convert_unit_saved_sliced => (MatrixOption::ConvertUnit, Input::Saved, true);
    matrix_orient_stl_unsliced => (MatrixOption::Orient, Input::Stl, false);
    matrix_orient_stl_sliced => (MatrixOption::Orient, Input::Stl, true);
    matrix_orient_plain_unsliced => (MatrixOption::Orient, Input::Plain, false);
    matrix_orient_plain_sliced => (MatrixOption::Orient, Input::Plain, true);
    matrix_orient_saved_unsliced => (MatrixOption::Orient, Input::Saved, false);
    matrix_orient_saved_sliced => (MatrixOption::Orient, Input::Saved, true);
    matrix_min_save_stl_unsliced => (MatrixOption::MinSave, Input::Stl, false);
    matrix_min_save_stl_sliced => (MatrixOption::MinSave, Input::Stl, true);
    matrix_min_save_plain_unsliced => (MatrixOption::MinSave, Input::Plain, false);
    matrix_min_save_plain_sliced => (MatrixOption::MinSave, Input::Plain, true);
    matrix_min_save_saved_unsliced => (MatrixOption::MinSave, Input::Saved, false);
    matrix_min_save_saved_sliced => (MatrixOption::MinSave, Input::Saved, true);
    matrix_load_defaultfila_stl_unsliced => (MatrixOption::LoadDefaultFila, Input::Stl, false);
    matrix_load_defaultfila_stl_sliced => (MatrixOption::LoadDefaultFila, Input::Stl, true);
    matrix_load_defaultfila_plain_unsliced => (MatrixOption::LoadDefaultFila, Input::Plain, false);
    matrix_load_defaultfila_plain_sliced => (MatrixOption::LoadDefaultFila, Input::Plain, true);
    matrix_load_defaultfila_saved_unsliced => (MatrixOption::LoadDefaultFila, Input::Saved, false);
    matrix_load_defaultfila_saved_sliced => (MatrixOption::LoadDefaultFila, Input::Saved, true);
    matrix_enable_timelapse_stl_unsliced => (MatrixOption::EnableTimelapse, Input::Stl, false);
    matrix_enable_timelapse_stl_sliced => (MatrixOption::EnableTimelapse, Input::Stl, true);
    matrix_enable_timelapse_plain_unsliced => (MatrixOption::EnableTimelapse, Input::Plain, false);
    matrix_enable_timelapse_plain_sliced => (MatrixOption::EnableTimelapse, Input::Plain, true);
    matrix_enable_timelapse_saved_unsliced => (MatrixOption::EnableTimelapse, Input::Saved, false);
    matrix_enable_timelapse_saved_sliced => (MatrixOption::EnableTimelapse, Input::Saved, true);
    matrix_export_statistics_stl_unsliced => (MatrixOption::ExportStatistics, Input::Stl, false);
    matrix_export_statistics_plain_unsliced => (MatrixOption::ExportStatistics, Input::Plain, false);
    matrix_export_statistics_saved_unsliced => (MatrixOption::ExportStatistics, Input::Saved, false);
}

fn run_option_case(case: &str, option: MatrixOption, input: Input, sliced: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament) = presets(root);
    let presets = ["--load-settings", &settings, "--load-filaments", &filament];
    let matrix = repo_root().join("tests/parity/export-3mf-option-matrix");
    let saved = fs::read(matrix.join("two-offcentre-saved.3mf")).unwrap();
    let plain = fs::read(matrix.join("two-offcentre.3mf")).unwrap();
    let stl = fs::read(matrix.join("two-offcentre.stl")).unwrap();
    let (filename, bytes): (&str, &[u8]) = match input {
        Input::Stl => ("model.stl", &stl),
        Input::Plain => ("model.3mf", &plain),
        Input::Saved => ("saved.3mf", &saved),
    };
    let mut args: Vec<String> = Vec::new();
    if !matches!(input, Input::Saved)
        || matches!(
            option,
            MatrixOption::LoadFilaments | MatrixOption::ExportStatistics
        )
    {
        args.extend(presets.iter().map(|s| (*s).to_owned()));
    }
    if matches!(option, MatrixOption::Outputdir) {
        args.extend(["--outputdir".to_owned(), ".".to_owned()]);
    }
    match option {
        MatrixOption::Arrange => args.extend(["--arrange".to_owned(), "1".to_owned()]),
        MatrixOption::ConvertUnit => args.push("--convert-unit".to_owned()),
        MatrixOption::Orient => args.extend(["--orient".to_owned(), "1".to_owned()]),
        MatrixOption::MinSave => args.push("--min-save".to_owned()),
        MatrixOption::LoadDefaultFila => args.push("--load-defaultfila".to_owned()),
        MatrixOption::EnableTimelapse => args.push("--enable-timelapse=1".to_owned()),
        MatrixOption::ExportStatistics => args.push("--export-statistics".to_owned()),
        MatrixOption::Slice | MatrixOption::Outputdir | MatrixOption::LoadFilaments => {}
    }
    if sliced {
        args.extend(["--slice".to_owned(), "1".to_owned()]);
    }
    let files: &[(&str, &[u8])] = &[(filename, bytes)];
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    if sliced {
        matches_native_sliced(root, &runner, case, &argv, files);
    } else {
        matches_native(root, &runner, case, &argv, files);
    }
}

fn matches_native_sliced(
    root: &Path,
    runner: &OrcaRunner,
    case: &str,
    args: &[&str],
    files: &[(&str, &[u8])],
) {
    let argv: Vec<&str> = args
        .iter()
        .copied()
        .chain(["--export-3mf", "out.3mf"])
        .chain(files.iter().map(|(name, _)| *name))
        .collect();
    let base = root.join(case);
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native {case}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares {case}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {case}"
    );
    compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
}
