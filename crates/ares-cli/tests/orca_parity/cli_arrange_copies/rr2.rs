use super::{
    FOREIGN_TOWER, K1, SAVED, SPIRAL, TOWER, TWO, TWO_PLATES, compare, rewrite_project_settings,
};
use serde_json::{Value, json};

fn without(settings: &mut Value, keys: &[&str]) {
    for key in keys {
        settings.as_object_mut().unwrap().remove(*key);
    }
}

#[test]
fn non_bbl_3mf_repetitions_refuse_slice_all_like_native() {
    compare(
        "foreign-rep2",
        "fa.3mf",
        FOREIGN_TOWER,
        false,
        &["--repetitions", "2"],
    );
    compare(
        "foreign-rep1",
        "fa.3mf",
        FOREIGN_TOWER,
        false,
        &["--repetitions", "1"],
    );
}

#[test]
fn by_object_keeps_only_printable_copies_like_native() {
    compare(
        "saved-by-object-rep24-skip",
        "saved.3mf",
        SAVED,
        false,
        &[
            "--repetitions",
            "24",
            "--arrange",
            "1",
            "--print-sequence=by object",
            "--skip-objects",
            "1,2",
        ],
    );
    compare(
        "saved-by-object-rep8-scale3",
        "saved.3mf",
        SAVED,
        true,
        &[
            "--repetitions",
            "8",
            "--scale",
            "3",
            "--arrange",
            "1",
            "--print-sequence=by object",
        ],
    );
}

#[test]
fn missing_or_short_tower_lists_match_native() {
    let missing_x = rewrite_project_settings(TWO, |settings| {
        without(settings, &["wipe_tower_x"]);
        settings["wipe_tower_y"] = json!(["0"]);
        settings["enable_prime_tower"] = json!("1");
    });
    compare(
        "two-missing-x-rep17-scale4",
        "two-missing-x.3mf",
        &missing_x,
        true,
        &["--repetitions", "17", "--scale", "4"],
    );
    let missing_y = rewrite_project_settings(TWO, |settings| {
        settings["wipe_tower_x"] = json!(["0"]);
        without(settings, &["wipe_tower_y"]);
    });
    compare(
        "two-missing-y-rep6-scale4",
        "two-missing-y.3mf",
        &missing_y,
        true,
        &["--repetitions", "6", "--scale", "4", "--arrange", "1"],
    );
    let plates_missing = rewrite_project_settings(TWO_PLATES, |settings| {
        without(settings, &["wipe_tower_x", "wipe_tower_y"]);
    });
    compare(
        "plates-missing-both-rep5",
        "plates-missing.3mf",
        &plates_missing,
        true,
        &["--repetitions", "5"],
    );
    let tower_missing_x = rewrite_project_settings(TOWER, |settings| {
        without(settings, &["wipe_tower_x"]);
        settings["wipe_tower_y"] = json!(["30"]);
    });
    compare(
        "tower-missing-x-rep1",
        "tower-missing-x.3mf",
        &tower_missing_x,
        true,
        &["--repetitions", "1", "--allow-rotations"],
    );
}

#[test]
fn skipped_duplicate_reports_native_empty_plate_reason() {
    let mut spiral = SPIRAL.to_vec();
    spiral.extend(["--repetitions", "2", "--scale", "14"]);
    compare("k1-scale14-rep2-spiral", "k1.3mf", K1, false, &spiral);
    compare(
        "k1-scale14-rep8",
        "k1.3mf",
        K1,
        false,
        &["--repetitions", "8", "--scale", "14"],
    );
}
