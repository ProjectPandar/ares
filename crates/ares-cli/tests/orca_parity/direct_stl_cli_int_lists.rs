use super::direct_stl_print_options_support::{full_presets, run_case, stl};

fn actions<'a>(extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = extra.to_vec();
    args.extend(["--slice", "0", "--outputdir", "out"]);
    args
}

#[test]
fn load_filament_ids_coerces_and_trims_operands_like_native() {
    let presets = full_presets();
    let input = stl("clean.stl");
    for (case, value) in [
        ("ids-trailing-comma", "1,"),
        ("ids-spaces", " 1 "),
        ("ids-malformed", "a,"),
        ("ids-empty-operand", ""),
    ] {
        let args = actions(&["--load-filament-ids", value]);
        run_case(case, &args, &presets, &[&input], 0);
    }
}

#[test]
fn repeated_load_filament_ids_append_across_occurrences() {
    let presets = full_presets();
    let inputs = [stl("clean.stl"), stl("repeat-tail.stl")];
    let args = actions(&["--load-filament-ids", "1", "--load-filament-ids", "1"]);
    run_case(
        "ids-repeated",
        &args,
        &presets,
        &[&inputs[0], &inputs[1]],
        0,
    );
}

#[test]
fn clone_objects_coerces_and_trims_operands_like_native() {
    let presets = full_presets();
    let input = stl("clean.stl");
    for (case, value) in [
        ("clone-trailing-comma", "1,"),
        ("clone-spaces", " 1 "),
        ("clone-malformed", "a,"),
        ("clone-empty-operand", ""),
    ] {
        let args = actions(&["--clone-objects", value]);
        run_case(case, &args, &presets, &[&input], 0);
    }
}

#[test]
fn skip_objects_coerces_and_trims_operands_like_native() {
    let presets = full_presets();
    let input = stl("clean.stl");
    for (case, value) in [
        ("skip-trailing-comma", "22,"),
        ("skip-spaces", " 22 "),
        ("skip-malformed", "22x,"),
        ("skip-empty-operand", ""),
    ] {
        let args = actions(&["--skip-objects", value]);
        run_case(case, &args, &presets, &[&input], 0);
    }
}
