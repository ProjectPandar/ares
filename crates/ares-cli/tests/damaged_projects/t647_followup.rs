use super::support::Runner;
use super::t647_zip::{E, base_from, build, find};

const SAVED: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const CUT_FRUSTUM: &[u8] = include_bytes!("../../../../tests/parity/planar-cut/cut-frustum.3mf");
const IMAGES: &[u8] =
    include_bytes!("../../../../tests/parity/saved-many-plates/images-on-first-plate.3mf");
const COVER: &[u8] = include_bytes!("../../../../tests/parity/saved-many-plates/cover-files.3mf");
const PLAIN: &[u8] =
    include_bytes!("../../../../tests/parity/two-loaded-filament-arrange/plain-extruder2.3mf");
const MK4: &[u8] = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const X1C: &[u8] = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
const SAVED_CUT: &[u8] =
    include_bytes!("../../../../tests/parity/export-stl-saved-project/saved-cut.3mf");
const LAYER_RANGES: &[u8] =
    include_bytes!("../../../../tests/parity/object-layer-profiles/layer-ranges.3mf");
const UNNAMED: &[u8] =
    include_bytes!("../../../../tests/parity/export-stl-saved-project/saved-unnamed.3mf");

const INFO: &[&str] = &["--info"];
const SLICE1: &[&str] = &["--slice", "1", "--outputdir", "out"];
const SLICE0: &[&str] = &["--slice", "0", "--outputdir", "out"];
const EXPORT3MF: &[&str] = &["--export-3mf", "out.3mf"];
const EXPORTSTL: &[&str] = &["--arrange", "0", "--export-stl", "--outputdir", "out"];

type Case = (
    String,
    Vec<u8>,
    Vec<(&'static str, &'static [&'static str], i32)>,
);

fn fixture(input: &[u8]) -> Vec<E> {
    base_from(input)
}

fn change(input: &[u8], name: &str, edit: impl FnOnce(&mut E)) -> Vec<u8> {
    let mut entries = fixture(input);
    edit(find(&mut entries, name));
    build(&entries, &[], &[], &[], 0)
}

fn bad(input: &[u8], name: &str, kind: &str) -> Vec<u8> {
    change(input, name, |entry| match kind {
        "empty" => {
            entry.payload.clear();
            entry.crc = 0;
            entry.method = 0;
            entry.local = Default::default();
            entry.flags = 0x800;
        }
        "dir" => entry.eattr = 0x10,
        "crc" => entry.crc ^= 1,
        "method" => {
            entry.method = 99;
            entry.local.method = Some(99);
        }
        _ => {
            entry.flags |= 1;
            entry.local.flags = Some(entry.flags);
        }
    })
}

fn rename(input: &[u8], name: &str, replacement: &str) -> Vec<u8> {
    change(input, name, |entry| {
        entry.name = replacement.as_bytes().to_vec()
    })
}

fn rename_aux(input: &[u8], name: &str, replacement: &str) -> Vec<u8> {
    change(input, name, |entry| {
        entry.name = replacement.as_bytes().to_vec()
    })
}

fn secret_submodel_dir() -> Vec<u8> {
    let mut entries = fixture(UNNAMED);
    let entry = entries
        .iter_mut()
        .find(|entry| {
            entry.name.starts_with(b"3D/")
                && entry.name.ends_with(b".model")
                && entry.name != b"3D/3dmodel.model"
        })
        .expect("submodel member");
    entry.eattr = 0x10;
    build(&entries, &[], &[], &[], 0)
}

fn standard(expected: [i32; 3]) -> Vec<(&'static str, &'static [&'static str], i32)> {
    vec![
        ("info", INFO, expected[0]),
        ("slice1", SLICE1, expected[1]),
        ("3mf", EXPORT3MF, expected[2]),
    ]
}

pub(super) fn followup_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    let mut push = |label: &str, data: Vec<u8>, routes| {
        cases.push((label.to_owned(), data, routes));
    };

    for kind in ["crc", "encrypted", "method", "empty", "dir"] {
        push(
            &format!("plate-json-{kind}"),
            bad(CUT_FRUSTUM, "Metadata/plate_1.json", kind),
            standard([0, 0, 0]),
        );
        push(
            &format!("filament-sequence-{kind}"),
            bad(IMAGES, "Metadata/filament_sequence.json", kind),
            standard([0, 0, 0]),
        );
        push(
            &format!("plain-model-settings-{kind}"),
            bad(PLAIN, "Metadata/model_settings.config", kind),
            standard([0, 205, 0]),
        );
    }
    for kind in ["crc", "encrypted", "method", "empty"] {
        let suffix = match kind {
            "crc" => "crc",
            "encrypted" => "encrypted",
            "method" => "method",
            _ => "empty",
        };
        push(
            &format!("project-settings-{suffix}-mk4-export-stl"),
            bad(MK4, "Metadata/project_settings.config", kind),
            vec![("stl", EXPORTSTL, 0)],
        );
        push(
            &format!("project-settings-{suffix}-x1c-export-stl"),
            bad(X1C, "Metadata/project_settings.config", kind),
            vec![("stl", EXPORTSTL, 0)],
        );
    }
    for picture in [
        "Metadata/plate_1.png",
        "Metadata/plate_no_light_1.png",
        "Metadata/top_1.png",
        "Metadata/pick_1.png",
    ] {
        for kind in ["crc", "encrypted", "method", "empty"] {
            push(
                &format!("picture-{}-{kind}", picture.rsplit('/').next().unwrap()),
                bad(IMAGES, picture, kind),
                vec![("3mf", EXPORT3MF, 0)],
            );
        }
    }
    for kind in ["crc", "encrypted", "method", "empty", "dir"] {
        push(
            &format!("auxiliary-thumbnail-{kind}"),
            bad(COVER, "Auxiliaries/.thumbnails/thumbnail_middle.png", kind),
            vec![("3mf", EXPORT3MF, 0)],
        );
    }
    for (label, input, name, expected) in [
        (
            "model-settings-dir",
            IMAGES,
            "Metadata/model_settings.config",
            [250, 250, 250],
        ),
        (
            "cut-information-dir",
            SAVED_CUT,
            "Metadata/cut_information.xml",
            [250, 250, 250],
        ),
        (
            "layer-ranges-dir",
            LAYER_RANGES,
            "Metadata/layer_config_ranges.xml",
            [250, 250, 250],
        ),
    ] {
        push(label, bad(input, name, "dir"), standard(expected));
    }
    push(
        "root-model-dir",
        bad(SAVED, "3D/3dmodel.model", "dir"),
        standard([250, 250, 250]),
    );
    push(
        "submodel-dir",
        secret_submodel_dir(),
        vec![
            ("info", INFO, 0),
            ("3mf", EXPORT3MF, 0),
            ("slice0", SLICE0, 206),
        ],
    );
    for (label, data) in [
        (
            "model-settings-dot-slash",
            rename(
                IMAGES,
                "Metadata/model_settings.config",
                "./Metadata/model_settings.config",
            ),
        ),
        (
            "model-settings-leading-slash",
            rename(
                IMAGES,
                "Metadata/model_settings.config",
                "/Metadata/model_settings.config",
            ),
        ),
    ] {
        push(label, data, standard([0, 0, 0]));
    }
    push(
        "thumbnail-backslash",
        rename_aux(
            COVER,
            "Auxiliaries/.thumbnails/thumbnail_middle.png",
            "Auxiliaries\\.thumbnails\\thumbnail_middle.png",
        ),
        standard([0, 0, 0]),
    );
    push(
        "plain-model-settings-backslash",
        rename(
            PLAIN,
            "Metadata/model_settings.config",
            "Metadata\\model_settings.config",
        ),
        standard([0, 205, 0]),
    );
    push(
        "x1c-project-settings-backslash",
        rename(
            X1C,
            "Metadata/project_settings.config",
            "Metadata\\project_settings.config",
        ),
        vec![("3mf", EXPORT3MF, 0), ("stl", EXPORTSTL, 0)],
    );
    cases
}

pub(super) fn run(runner: &Runner, cases: Vec<Case>) {
    for (label, data, routes) in &cases {
        for (route, args, expected) in routes {
            let (native, _) = super::support::compare(
                runner,
                &format!("{label}-{route}"),
                ("saved.3mf", data),
                args,
                |_| {},
            );
            assert_eq!(native.code, Some(*expected), "{label}-{route}");
        }
    }
}
