use super::{FIRST, OrcaRunner, SETTINGS, Value, fs, json, paired, root};
use crate::case_support::export_3mf_sliced_rejection::rewrite_project;

const ENDER_3: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");

#[test]
fn rotation_fits_a_long_prism_on_the_narrow_saved_plate() {
    compare("narrow-enabled", true, "1", &["--allow-rotations"]);
}

#[test]
fn rotation_uses_the_last_true_flag_on_the_narrow_saved_plate() {
    compare(
        "narrow-last-on",
        true,
        "1",
        &["--allow-rotations=0", "--allow-rotations"],
    );
}

#[test]
fn rotation_changes_arrangement_on_a_fitting_saved_plate() {
    compare("fits-enabled", false, "1", &["--allow-rotations"]);
}

#[test]
fn rotation_defaults_off_on_a_fitting_saved_plate() {
    compare("fits-default", false, "1", &[]);
}

#[test]
fn rotation_uses_the_last_off_flag_on_a_fitting_saved_plate() {
    compare(
        "fits-last-off",
        false,
        "1",
        &["--allow-rotations", "--allow-rotations=OFF"],
    );
}

#[test]
fn rotation_does_not_arrange_a_fixed_saved_plate() {
    compare("fits-fixed", false, "0", &["--allow-rotations"]);
}

fn compare(label: &str, narrow: bool, arrange: &str, rotations: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(&format!("saved-arrange-rotations-{label}-"));
    let half_width = if narrow { 34 } else { 13 };
    let project = rewrite_project(ENDER_3, |name, text| match name {
        "3D/Objects/cube10.stl_1.model" => [("x", half_width), ("y", 4), ("z", 1)]
            .into_iter()
            .fold(text.to_owned(), |mesh, (axis, half)| {
                mesh.replace(&format!("{axis}=\"5\""), &format!("{axis}=\"{half}\""))
                    .replace(&format!("{axis}=\"-5\""), &format!("{axis}=\"-{half}\""))
            }),
        "3D/3dmodel.model" => {
            let center = if narrow { "26 46 1" } else { "110 110 1" };
            text.replace("110 110 5\"", &format!("{center}\""))
        }
        SETTINGS if narrow => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["printable_area"] = json!(["0x0", "52x0", "52x92", "0x92"]);
            settings["printer_structure"] = json!("corexy");
            settings.to_string()
        }
        _ => text.to_owned(),
    });
    fs::write(root.join("project.3mf"), project).unwrap();
    let flags = [["--arrange", arrange].as_slice(), rotations].concat();
    paired(&runner, &root, (label, "1"), &flags, (0, FIRST, None));
}
