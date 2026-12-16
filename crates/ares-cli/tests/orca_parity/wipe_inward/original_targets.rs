//! Pre-seam loop targets for inward wipe support.

use super::compare_mk4;

#[test]
fn inner_outer_full_distance_uses_pre_seam_targets() {
    compare_mk4(
        "inward-io-full-original-",
        &[
            "--wipe-inward=1",
            "--wall-sequence=inner wall/outer wall",
            "--wipe-inward-distance=100%",
        ],
    );
}

#[test]
fn inner_outer_literal_distance_uses_pre_seam_targets() {
    compare_mk4(
        "inward-io-literal-original-",
        &[
            "--wipe-inward=1",
            "--wall-sequence=inner wall/outer wall",
            "--wipe-inward-distance=1",
        ],
    );
}

#[test]
fn inner_outer_wide_outer_wall_uses_pre_seam_targets() {
    compare_mk4(
        "inward-io-wide-original-",
        &[
            "--wipe-inward=1",
            "--wall-sequence=inner wall/outer wall",
            "--outer-wall-line-width=0.52",
            "--wipe-inward-distance=80%",
        ],
    );
}

#[test]
fn sandwich_narrow_outer_wall_uses_pre_seam_targets() {
    compare_mk4(
        "inward-ioi-narrow-original-",
        &[
            "--wipe-inward=1",
            "--wall-sequence=inner-outer-inner wall",
            "--outer-wall-line-width=0.36",
            "--wipe-inward-distance=80%",
        ],
    );
}

#[test]
fn inner_outer_percentage_wipe_keeps_its_local_target() {
    compare_mk4(
        "inward-io-percentage-control-",
        &[
            "--wipe-inward=1",
            "--wall-sequence=inner wall/outer wall",
            "--wipe-inward-distance=80%",
        ],
    );
}
