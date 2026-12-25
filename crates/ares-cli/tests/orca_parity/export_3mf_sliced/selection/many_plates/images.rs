//! Which stored plate images and covers an export without OpenGL keeps
//! (`OrcaSlicer.cpp:5346-5373,7430,7695-7745`, `bbs_3mf.cpp:6530-6634,7072-7118`).
use super::{Presets, compare};

const FIRST: &str = "images-on-first-plate.3mf";
const SECOND: &str = "images-on-second-plate.3mf";
const BOTH: &str = "images-on-both-plates.3mf";
const COVER_FILES: &str = "cover-files.3mf";
const COVER_FROM_PLATE: &str = "cover-from-first-plate.3mf";
const COLOUR: &str = "--filament-colour=#112233";

fn kept(fixture: &str, action: &[&str], plates: &[u32]) {
    compare(fixture, Presets::Embedded, action, plates);
}

#[test]
fn images_of_all_sliced_plates_match_native() {
    kept(BOTH, &["--slice", "0"], &[1, 2]);
}

#[test]
fn images_of_the_selected_plate_match_native() {
    kept(BOTH, &["--slice", "2"], &[2]);
}

#[test]
fn images_of_an_unsliced_project_match_native() {
    kept(BOTH, &[], &[]);
}

#[test]
fn images_of_arranged_plates_match_native() {
    kept(BOTH, &["--slice", "0", "--arrange", "1"], &[1]);
}

#[test]
fn images_of_oriented_plates_match_native() {
    kept(BOTH, &["--slice", "0", "--orient", "1"], &[1, 2]);
}

#[test]
fn images_of_the_other_plate_after_orienting_match_native() {
    kept(FIRST, &["--slice", "2", "--orient", "1"], &[2]);
}

#[test]
fn images_of_a_recoloured_plate_match_native() {
    kept(FIRST, &["--slice", "1", COLOUR], &[1]);
}

#[test]
fn images_of_the_other_plate_after_recolouring_match_native() {
    kept(FIRST, &["--slice", "2", COLOUR], &[2]);
}

#[test]
fn images_on_the_second_plate_only_match_native() {
    kept(SECOND, &["--slice", "0"], &[1, 2]);
}

#[test]
fn images_on_the_second_plate_after_slicing_the_first_match_native() {
    kept(SECOND, &["--slice", "1"], &[1]);
}

#[test]
fn auxiliary_covers_of_all_plates_match_native() {
    kept(COVER_FILES, &["--slice", "0"], &[1, 2]);
}

#[test]
fn auxiliary_covers_of_one_plate_match_native() {
    kept(COVER_FILES, &["--slice", "1"], &[1]);
}

#[test]
fn covers_from_the_first_plate_match_native() {
    kept(COVER_FROM_PLATE, &["--slice", "0"], &[1, 2]);
}

#[test]
fn covers_from_the_first_plate_of_an_unsliced_project_match_native() {
    kept(COVER_FROM_PLATE, &[], &[]);
}
