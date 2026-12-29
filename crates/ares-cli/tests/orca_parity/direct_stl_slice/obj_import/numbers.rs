use super::{
    fixture,
    harness::{
        Harness, assemble_args, compare_failure, compare_success, harness, slice_args, stage_files,
    },
};

fn with_first_vertex(first: &str) -> Vec<u8> {
    String::from_utf8(fixture::plain())
        .unwrap()
        .replacen("v 108 122 0\n", &format!("v {first}\n"), 1)
        .into_bytes()
}

fn positional_case(harness: &Harness, label: &str, first: &str, expected_exit: Option<i32>) {
    let input = with_first_vertex(first);
    let filename = "cube.obj";
    let input_path = std::path::Path::new(filename);
    let native = slice_args(harness, input_path, true);
    let ares = slice_args(harness, input_path, false);
    let stage = |cwd: &std::path::Path| {
        std::fs::write(cwd.join(filename), &input).unwrap();
    };
    if let Some(exit) = expected_exit {
        compare_failure(harness, label, exit, (&native, &ares), &stage);
    } else {
        compare_success(harness, label, &native, &ares, &stage);
    }
}

#[test]
fn obj_vertex_number_words_match_native() {
    let harness = harness("numbers-obj");
    positional_case(&harness, "hex", "0x1p7 122 0", Some(250));
    positional_case(&harness, "leading-blanks", " 108 122 0", None);
    positional_case(&harness, "leading-plus", "+108 122 0", None);
    positional_case(&harness, "dot-leading", ".5 122 0", None);
    positional_case(&harness, "trailing-dot", "108. 122 0", None);
    positional_case(&harness, "incomplete-e", "108e 122 0", Some(250));
    positional_case(&harness, "incomplete-e-plus", "108e+ 122 0", Some(250));
    positional_case(&harness, "text-behind", "108.5abc 122 0", Some(250));
    positional_case(
        &harness,
        "long-digits",
        "108.123456789012345678901 122 0",
        None,
    );
    positional_case(&harness, "overflow", "1e400 122 0", Some(206));
    positional_case(&harness, "inf", "inf 122 0", Some(206));
    positional_case(&harness, "nan", "nan 122 0", Some(206));
}

fn assemble_mtl(harness: &Harness, label: &str, kd: &str) {
    let mtl = format!("newmtl red\n{kd}\nnewmtl blue\nKd 0.1 0.2 0.9\n");
    let obj = fixture::mtl_obj();
    let list = fixture::assemble_list("cube_mtl.obj");
    let native = assemble_args(harness, "list.json", true, true);
    let ares = assemble_args(harness, "list.json", false, true);
    compare_success(harness, label, &native, &ares, &|cwd| {
        stage_files(
            cwd,
            &[
                ("cube_mtl.obj", &obj),
                ("cube.mtl", mtl.as_bytes()),
                ("list.json", &list),
            ],
        );
    });
}

#[test]
fn mtl_kd_number_words_match_native() {
    let harness = harness("numbers-mtl");
    assemble_mtl(&harness, "hex", "Kd 0x1.8p-1 0.1 0.1");
    assemble_mtl(&harness, "leading-plus", "Kd +0.9 0.1 0.1");
    assemble_mtl(&harness, "leading-blanks", "Kd  0.9 0.1 0.1");
    assemble_mtl(&harness, "dot-leading", "Kd .5 0.1 0.1");
    assemble_mtl(&harness, "trailing-dot", "Kd 0.9. 0.1 0.1");
    assemble_mtl(&harness, "incomplete-e", "Kd 0.9e 0.1 0.1");
    assemble_mtl(&harness, "incomplete-e-plus", "Kd 0.9e+ 0.1 0.1");
    assemble_mtl(&harness, "text-behind", "Kd 0.9abc 0.1 0.1");
    assemble_mtl(
        &harness,
        "long-digits",
        "Kd 0.123456789012345678901 0.1 0.1",
    );
    assemble_mtl(&harness, "overflow", "Kd 1e400 0.1 0.1");
    assemble_mtl(&harness, "inf", "Kd inf 0.1 0.1");
    assemble_mtl(&harness, "nan", "Kd nan 0.1 0.1");
}
