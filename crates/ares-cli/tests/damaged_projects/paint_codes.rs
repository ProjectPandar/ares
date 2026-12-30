use std::io::{Cursor, Read};

use super::support::{Runner, compare, replace_members};

const SHARED: &[u8] = include_bytes!("../../../../tests/parity/shared-mesh-components.3mf");
const PAINTED: &[u8] =
    include_bytes!("../../../../tests/parity/painted-beam/painted-split-beam-on.3mf");
const ATTRS: [&str; 4] = [
    "paint_supports",
    "paint_color",
    "paint_seam",
    "paint_fuzzy_skin",
];
const CODES: [&str; 12] = [
    "G", "1c", "44", "3", "D0", "D", "001", "FFC", "ZZ", "444", "40", "1F",
];

fn model_names(input: &[u8]) -> Vec<String> {
    let archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    archive
        .file_names()
        .filter(|name| name.ends_with(".model"))
        .map(str::to_owned)
        .collect()
}

fn member(input: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn with_first_triangle_attr(input: &[u8], attr: &str, code: &str) -> Vec<u8> {
    for name in model_names(input) {
        let bytes = member(input, &name);
        let text = std::str::from_utf8(&bytes).unwrap();
        let Some(start) = text.find("<triangle ") else {
            continue;
        };
        let Some(open_end) = text[start..].find('>').map(|offset| start + offset) else {
            continue;
        };
        let tag = &text[start..open_end];
        let marker = format!("{attr}=\"");
        let edited = if let Some(value_start) = tag.find(&marker) {
            let value_start = start + value_start + marker.len();
            let value_end = text[value_start..].find('"').unwrap() + value_start;
            format!("{}{}{}", &text[..value_start], code, &text[value_end..])
        } else {
            let attribute = format!("{attr}=\"{code}\" ");
            format!(
                "{}{attribute}{}",
                &text[..start + "<triangle ".len()],
                &text[start + "<triangle ".len()..]
            )
        };
        return replace_members(input, &[(name.as_str(), Some(edited.into_bytes()))]);
    }
    panic!("no triangle found");
}

#[test]
fn malformed_paint_codes_match_native() {
    let Some(runner) = Runner::from_env("paint-codes") else {
        return;
    };
    for attr in ATTRS {
        for code in CODES {
            let damaged = with_first_triangle_attr(SHARED, attr, code);
            let label = format!("{attr}-{code}");
            compare(
                &runner,
                &format!("{label}-info"),
                ("shared.3mf", &damaged),
                &["--info"],
                |_| {},
            );
            compare(
                &runner,
                &format!("{label}-export"),
                ("shared.3mf", &damaged),
                &["--export-3mf", "out.3mf"],
                |_| {},
            );
        }
    }
}

#[test]
fn malformed_paint_slicing_matches_native() {
    let Some(runner) = Runner::from_env("paint-slice") else {
        return;
    };
    for attr in ATTRS {
        for code in ["3", "44", "FFC"] {
            let damaged = with_first_triangle_attr(PAINTED, attr, code);
            compare(
                &runner,
                &format!("slice-{attr}-{code}"),
                ("painted.3mf", &damaged),
                &["--slice", "1", "--outputdir", "out"],
                |_| {},
            );
        }
    }
}
