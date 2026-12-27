use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");

fn member(input: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn edit_text(input: &[u8], name: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    let text = String::from_utf8(member(input, name)).unwrap();
    replace_members(input, &[(name, Some(edit(&text).into_bytes()))])
}

#[test]
fn missing_or_wrong_namespaces_match_native() {
    let Some(runner) = Runner::from_env("s3-namespaces") else {
        return;
    };
    let model = edit_text(SIMPLE, "3D/3dmodel.model", |text| {
        text.replacen(
            " xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"",
            "",
            1,
        )
    });
    let wrong = edit_text(SIMPLE, "3D/3dmodel.model", |text| {
        text.replacen(
            "http://schemas.microsoft.com/3dmanufacturing/core/2015/02",
            "http://example.com/wrong",
            1,
        )
    });
    let root_rels = edit_text(SIMPLE, "_rels/.rels", |text| {
        text.replacen(
            " xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"",
            "",
            1,
        )
    });
    let sub_rels = edit_text(SIMPLE, "3D/_rels/3dmodel.model.rels", |text| {
        text.replacen(
            " xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"",
            "",
            1,
        )
    });
    for (label, input) in [
        ("missing-model-xmlns", model),
        ("wrong-model-xmlns", wrong),
        ("missing-root-rels-xmlns", root_rels),
        ("missing-sub-rels-xmlns", sub_rels),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}

#[test]
fn production_prefix_and_root_name_match_native() {
    let Some(runner) = Runner::from_env("s3-prefix-root") else {
        return;
    };
    let q_prefix = edit_text(SIMPLE, "3D/3dmodel.model", |text| {
        text.replace(
            "xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\"",
            "xmlns:q=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\"",
        )
        .replace("requiredextensions=\"p\"", "requiredextensions=\"q\"")
        .replace("p:path", "q:path")
        .replace("p:UUID", "q:UUID")
        .replace("p:uuid", "q:uuid")
    });
    let other_root = edit_text(SIMPLE, "3D/3dmodel.model", |text| {
        text.replacen("<model ", "<wrapper ", 1)
            .replacen("</model>", "</wrapper>", 1)
    });
    for (route, args) in [
        ("info", vec!["--info"]),
        ("export", vec!["--export-3mf", "out.3mf"]),
    ] {
        let case = format!("q-production-prefix-{route}");
        let (native, _) = compare(&runner, &case, ("saved.3mf", &q_prefix), &args, |_| {});
        assert_eq!(native.code, Some(0), "{case}");
    }
    let (native, _) = compare(
        &runner,
        "other-root-name-info",
        ("saved.3mf", &other_root),
        &["--info"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
}

#[test]
fn prefixed_core_elements_are_ignored_like_native() {
    let Some(runner) = Runner::from_env("s3-core-elements") else {
        return;
    };
    let prefixed = edit_text(SIMPLE, "3D/3dmodel.model", |text| {
        let mut text = text.replacen(
            "xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"",
            "xmlns:x=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"",
            1,
        );
        for name in [
            "model",
            "metadata",
            "resources",
            "object",
            "mesh",
            "vertices",
            "vertex",
            "triangles",
            "triangle",
            "components",
            "component",
            "build",
            "item",
        ] {
            text = text
                .replace(&format!("<{name}"), &format!("<x:{name}"))
                .replace(&format!("</{name}"), &format!("</x:{name}"));
        }
        text
    });
    for (route, args) in [
        ("info", vec!["--info"]),
        ("export", vec!["--export-3mf", "out.3mf"]),
    ] {
        let case = format!("prefixed-core-{route}");
        let (native, _) = compare(&runner, &case, ("saved.3mf", &prefixed), &args, |_| {});
        assert_eq!(native.code, Some(250), "{case}");
    }
}
