use std::fs;
use std::path::Path;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

mod saved_orient_filament;

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_d15() {
    check("tests/adaptive/d15.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_d30() {
    check("tests/adaptive/d30.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_resource_control() {
    check("tests/parity/3mf-resource-build/control.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_resource_positive() {
    check("tests/parity/3mf-resource-build/positive.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_item_ignore_control() {
    check("tests/parity/3mf-resource-item-ignore/control.3mf");
}

#[test]
fn unsliced_saved_single_object_export_orient_matches_native_item_ignore_positive() {
    check("tests/parity/3mf-resource-item-ignore/positive.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_crossing_gaps() {
    check("tests/parity/mesh-edge-pairing/crossing-gaps.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_two_objects_absent() {
    check("tests/parity/object-layer-profiles/two-objects-absent.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_explicit_shared() {
    check("tests/parity/shared-mesh-centering/explicit-shared.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_belt_by_object() {
    check("tests/parity/belt-placement/by-object.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_belt_distinct() {
    check("tests/parity/belt-placement/distinct.3mf");
}

#[test]
fn unsliced_saved_multi_object_export_orient_matches_native_crosshatch_control() {
    check("tests/parity/crosshatch-ordering/control.3mf");
}

#[test]
fn unsliced_saved_single_object_export_without_orient_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("orient-plain-control");
    run_compare(&runner, &root, "tests/adaptive/d15.3mf", &[]);
}

/// Multi-plate inputs are resaved by Native first so the loaded settings use
/// the Native-saved form, then compared under `--orient 1` in both lanes.
#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_rotated_two_cubes() {
    check_resaved("tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_auto_brim_on_both_plates() {
    check_resaved("tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_auto_brim_on_first_plate() {
    check_resaved("tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_auto_brim_on_second_plate() {
    check_resaved("tests/parity/belt-brim-fallback/auto-brim-on-second-plate.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_two_plates() {
    check_resaved("tests/parity/custom-gcode-overview/two-plates.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_selected_plate_absent() {
    check_resaved("tests/parity/object-layer-profiles/selected-plate-absent.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_selected_plate() {
    check_resaved("tests/parity/object-layer-profiles/selected-plate.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_align_cross_plate_two_objects() {
    check_resaved("tests/parity/planar-cut/align-cross-plate-two-objects.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_distribute_three_objects_two_plates() {
    check_resaved("tests/parity/planar-cut/distribute-three-objects-two-plates.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_default_scope() {
    check_resaved("tests/parity/shared-mesh-centering/default-scope.3mf");
}

#[test]
fn unsliced_saved_multi_plate_export_orient_matches_native_plate_local() {
    check_resaved("tests/parity/shared-mesh-centering/plate-local.3mf");
}

fn check(path: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tag = Path::new(path)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let root = runner.work_dir().join(format!("orient-{tag}"));
    run_compare(&runner, &root, path, &["--orient", "1"]);
}

fn check_resaved(path: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tag = Path::new(path)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let root = runner.work_dir().join(format!("orient-resaved-{tag}"));
    let resaved = resave_native(&runner, &root, path);
    run_compare_source(&runner, &root, &resaved, &["--orient", "1"]);
}

pub(super) fn resave_native(runner: &OrcaRunner, root: &Path, path: &str) -> std::path::PathBuf {
    let dir = root.join("native-resave");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(repo_root().join(path), dir.join("saved.3mf")).unwrap();
    let result = crate::runner::native_command::output(
        std::process::Command::new(runner.bin())
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--arrange", "0", "--export-3mf", "resaved.3mf", "saved.3mf"]),
    );
    assert!(
        result.status.success(),
        "Native resave failed for {path} in {dir:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    dir.join("resaved.3mf")
}

fn run_compare(runner: &OrcaRunner, root: &Path, path: &str, orient: &[&str]) {
    let source = repo_root().join(path);
    run_compare_source(runner, root, &source, orient);
}

fn run_compare_source(runner: &OrcaRunner, root: &Path, source: &Path, orient: &[&str]) {
    run_compare_source_filtered(runner, root, source, orient, false);
}

pub(super) fn run_compare_source_filtered(
    runner: &OrcaRunner,
    root: &Path,
    source: &Path,
    orient: &[&str],
    ignore_project_settings: bool,
) {
    let path = source.display();
    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        let name = source.file_name().unwrap().to_str().unwrap().to_owned();
        fs::copy(source, cwd.join(&name)).unwrap();
        let mut args: Vec<String> = orient.iter().map(|flag| flag.to_string()).collect();
        args.extend(["--export-3mf".into(), "export.3mf".into(), name]);
        let result = crate::runner::native_command::output(
            std::process::Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(&args),
        );
        assert!(
            result.status.success(),
            "{bin:?} failed for {path} in {cwd:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&cwd.join("export.3mf"))
    };
    let mut native = export(runner.bin(), "native");
    let mut ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    if ignore_project_settings {
        native.retain(|(name, _)| name != "Metadata/project_settings.config");
        ares.retain(|(name, _)| name != "Metadata/project_settings.config");
    }
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

fn check_modelpart_resaved(path: &str, ignore_project_settings: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tag = path.replace(['/', '.'], "-");
    let root = runner.work_dir().join(format!("orient-modelpart-{tag}"));
    let resaved = resave_native(&runner, &root, path);
    run_compare_source_filtered(
        &runner,
        &root,
        &resaved,
        &["--orient", "1"],
        ignore_project_settings,
    );
}

const MODELPART_EXACT: &[&str] = &[
    "tests/parity/aligned-template-identity/aligned-global45-local45.3mf",
    "tests/parity/aligned-template-identity/aligned-local45.3mf",
    "tests/parity/aligned-template-identity/aligned-local90.3mf",
    "tests/parity/arachne-fuzzy-f2/external-none.3mf",
    "tests/parity/arachne-fuzzy-f2/inner-eligibility.3mf",
    "tests/parity/arachne-fuzzy-f2/none-external.3mf",
    "tests/parity/arachne-fuzzy-f2/open-width-crossing.3mf",
    "tests/parity/arachne-fuzzy-f2/overlap-priority.3mf",
    "tests/parity/arachne-fuzzy-f2/same-effect-types.3mf",
    "tests/parity/arachne-fuzzy-f2/two-active.3mf",
    "tests/parity/combine-infill-region-view/combined-density25.3mf",
    "tests/parity/combine-infill-region-view/combined-identical.3mf",
    "tests/parity/combine-infill-region-view/combined-sparse.3mf",
    "tests/parity/combine-infill-region-view/density25-without-combination.3mf",
    "tests/parity/combine-infill-region-view/one-layer-distinct.3mf",
    "tests/parity/fill-group-flow-ratio-key/equal-density.3mf",
    "tests/parity/fill-group-flow-ratio-key/global-ratio11.3mf",
    "tests/parity/fill-group-flow-ratio-key/local-speed45.3mf",
    "tests/parity/fill-group-flow-ratio-key/ratio-equal.3mf",
    "tests/parity/fill-group-flow-ratio-key/ratio11.3mf",
    "tests/parity/modifier-sparse-loss/A-C1.3mf",
    "tests/parity/modifier-sparse-loss/A-C2.3mf",
    "tests/parity/painted-fuzzy/stock-fuzzy-painted-modifier-fuzzy-settings.3mf",
    "tests/parity/painted-fuzzy/stock-fuzzy-painted-negative-volume.3mf",
    "tests/parity/painted-fuzzy/stock-fuzzy-painted-support-volume-blocker.3mf",
    "tests/parity/painted-fuzzy/stock-fuzzy-painted-support-volume-enforcer.3mf",
    "tests/parity/painted-fuzzy/stock-fuzzy-painted-two-model-parts.3mf",
    "tests/parity/saved-nonordinary-volumes/mixed.3mf",
    "tests/parity/saved-sliced-painted/color-multipart.3mf",
    "tests/parity/saved-sliced-painted/seam-multipart.3mf",
    "tests/parity/seam-gap-fill-group-key/absolute-equal.3mf",
    "tests/parity/seam-gap-fill-group-key/global-seam20.3mf",
    "tests/parity/seam-gap-fill-group-key/seam-equal.3mf",
    "tests/parity/seam-gap-fill-group-key/seam20.3mf",
    "tests/parity/shared-mesh-centering/local-id-bfs.3mf",
    "tests/parity/shared-mesh-centering/same-path-repeat.3mf",
    "tests/parity/zaa-modifier-ironing-admission/mixed-disabled.3mf",
    "tests/parity/zaa-modifier-ironing-admission/mixed.3mf",
    "tests/parity/zaa-modifier-ironing-admission/no-replacement.3mf",
];

const MODELPART_MEMBERSHIP: &[&str] = &[
    "tests/parity/bbl-eager-enforce/all-surfaces.3mf",
    "tests/parity/bbl-eager-enforce/bottom-only.3mf",
    "tests/parity/bbl-eager-enforce/top-and-bottom.3mf",
    "tests/parity/bbl-eager-enforce/top-only.3mf",
    "tests/parity/fan-layer-tag/control.3mf",
    "tests/parity/fan-layer-tag/target.3mf",
    "tests/parity/fan-reader-xyz/control.3mf",
    "tests/parity/fan-reader-xyz/target.3mf",
    "tests/parity/fan-speedup-sign/target.3mf",
    "tests/parity/ironing-equivalent-span/distinct-angle-control.3mf",
    "tests/parity/ironing-equivalent-span/equal-angle-target.3mf",
    "tests/parity/modifier-bottom-shell/arachne-equal.3mf",
    "tests/parity/modifier-bottom-shell/arachne-four.3mf",
    "tests/parity/modifier-bottom-shell/arachne-none.3mf",
    "tests/parity/modifier-bottom-shell/arachne-one.3mf",
    "tests/parity/modifier-bottom-shell/arachne-outside.3mf",
    "tests/parity/modifier-bottom-shell/arachne-overlap.3mf",
    "tests/parity/modifier-bottom-shell/arachne-zero.3mf",
    "tests/parity/modifier-bottom-shell/classic-equal.3mf",
    "tests/parity/modifier-bottom-shell/classic-four.3mf",
    "tests/parity/modifier-bottom-shell/classic-horizontal-four.3mf",
    "tests/parity/modifier-bottom-shell/classic-horizontal-none.3mf",
    "tests/parity/modifier-bottom-shell/classic-horizontal-one.3mf",
    "tests/parity/modifier-bottom-shell/classic-none.3mf",
    "tests/parity/modifier-bottom-shell/classic-one.3mf",
    "tests/parity/modifier-bottom-shell/classic-outside.3mf",
    "tests/parity/modifier-bottom-shell/classic-overlap.3mf",
    "tests/parity/modifier-bottom-shell/classic-zero.3mf",
    "tests/parity/modifier-top-shell/arachne-equal.3mf",
    "tests/parity/modifier-top-shell/arachne-four.3mf",
    "tests/parity/modifier-top-shell/arachne-none.3mf",
    "tests/parity/modifier-top-shell/arachne-one.3mf",
    "tests/parity/modifier-top-shell/arachne-outside.3mf",
    "tests/parity/modifier-top-shell/arachne-overlap.3mf",
    "tests/parity/modifier-top-shell/arachne-zero.3mf",
    "tests/parity/modifier-top-shell/classic-equal.3mf",
    "tests/parity/modifier-top-shell/classic-four.3mf",
    "tests/parity/modifier-top-shell/classic-horizontal-four.3mf",
    "tests/parity/modifier-top-shell/classic-horizontal-none.3mf",
    "tests/parity/modifier-top-shell/classic-horizontal-one.3mf",
    "tests/parity/modifier-top-shell/classic-none.3mf",
    "tests/parity/modifier-top-shell/classic-one.3mf",
    "tests/parity/modifier-top-shell/classic-outside.3mf",
    "tests/parity/modifier-top-shell/classic-overlap.3mf",
    "tests/parity/modifier-top-shell/classic-zero.3mf",
    "tests/parity/negative-volume-seam-occlusion/negative-target.3mf",
    "tests/parity/negative-volume-seam-occlusion/normal-control.3mf",
    "tests/parity/object-layer-ranges/modifier-baseline.3mf",
    "tests/parity/object-layer-ranges/modifier-range.3mf",
];

#[test]
fn unsliced_saved_multi_part_orient_matches_native_exact() {
    for &path in MODELPART_EXACT {
        check_modelpart_resaved(path, false);
    }
}

#[test]
fn unsliced_saved_multi_part_orient_matches_native_membership() {
    for &path in MODELPART_MEMBERSHIP {
        check_modelpart_resaved(path, true);
    }
}
