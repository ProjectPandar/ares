use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");
const MODEL: &str = "3D/3dmodel.model";
const ITEM: &str = "<item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 110 5\" printable=\"1\" auto_drop=\"1\"/>";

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

fn model_edit(change: impl Fn(&str) -> String) -> Vec<u8> {
    let text = String::from_utf8(member(SIMPLE, MODEL)).unwrap();
    replace_members(SIMPLE, &[(MODEL, Some(change(&text).into_bytes()))])
}

fn after_last(text: &str, needle: &str, insert: &str) -> String {
    let end = text.rfind(needle).unwrap() + needle.len();
    format!("{}{insert}{}", &text[..end], &text[end..])
}

#[test]
fn repeated_resources_and_builds_merge_like_native() {
    let Some(runner) = Runner::from_env("review-c-duplicates") else {
        return;
    };
    let original = String::from_utf8(member(SIMPLE, MODEL)).unwrap();
    let empty_build = model_edit(|text| after_last(text, "</build>", "<build/>"));
    let item_build =
        model_edit(|text| after_last(text, "</build>", &format!("<build>{ITEM}</build>")));
    let empty_resources = model_edit(|text| after_last(text, "</resources>", "<resources/>"));
    let object_start = original.find("<object id=\"2\"").unwrap();
    let object_end = original.find("</object>").unwrap() + "</object>".len();
    let object3 = original[object_start..object_end]
        .replacen("<object id=\"2\"", "<object id=\"3\"", 1)
        .replacen("00000001-61cb", "00000003-61cb", 1);
    let item3 = ITEM
        .replacen("objectid=\"2\"", "objectid=\"3\"", 1)
        .replacen("00000002-b1ec", "00000003-b1ec", 1);
    let second_resources = model_edit(|text| {
        let text = after_last(
            text,
            "</resources>",
            &format!("<resources>{object3}</resources>"),
        );
        let end = text.rfind("</build>").unwrap();
        format!("{}{item3}{}", &text[..end], &text[end..])
    });
    for (label, input) in [
        ("empty-build", empty_build),
        ("item-build", item_build.clone()),
        ("empty-resources", empty_resources),
        ("object-resources", second_resources),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &input), &["--info"], |_| {});
        assert_eq!(native.code, Some(0), "{label}");
        let case = format!("{label}-export");
        let (native, _) = compare(
            &runner,
            &case,
            ("saved.3mf", &input),
            &["--export-3mf", "out.3mf"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{case}");
    }
    let (native, _) = compare(
        &runner,
        "item-build-slice",
        ("saved.3mf", &item_build),
        &["--slice", "1", "--outputdir", "out"],
        |_| {},
    );
    assert_eq!(native.code, Some(155));
}

#[test]
fn build_before_resources_is_rejected_like_native() {
    let Some(runner) = Runner::from_env("review-c-order") else {
        return;
    };
    let swapped = model_edit(|text| {
        let resources_start = text.find("<resources>").unwrap();
        let resources_end = text.find("</resources>").unwrap() + "</resources>".len();
        let build_start = text.find("<build").unwrap();
        let build_end = text.find("</build>").unwrap() + "</build>".len();
        format!(
            "{}{}\n{}{}",
            &text[..resources_start],
            &text[build_start..build_end],
            &text[resources_start..resources_end],
            &text[build_end..]
        )
    });
    let (native, _) = compare(
        &runner,
        "build-before-resources",
        ("saved.3mf", &swapped),
        &["--info"],
        |_| {},
    );
    assert_eq!(native.code, Some(250));
    let empty_build_first = model_edit(|text| {
        let resources_start = text.find("<resources>").unwrap();
        format!(
            "{}<build/>\n{}",
            &text[..resources_start],
            &text[resources_start..]
        )
    });
    let (native, _) = compare(
        &runner,
        "empty-build-before-resources",
        ("saved.3mf", &empty_build_first),
        &["--info"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
}

#[test]
fn nested_metadatagroup_title_matches_native() {
    let Some(runner) = Runner::from_env("review-c-metadatagroup") else {
        return;
    };
    let object_title = model_edit(|text| {
        text.replacen(
            "</object>\n </resources>",
            "<metadatagroup><metadata name=\"Title\">inside</metadata></metadatagroup>\n  </object>\n </resources>",
            1,
        )
    });
    let item_title = model_edit(|text| {
        text.replacen(
            "auto_drop=\"1\"/>",
            "auto_drop=\"1\"><metadatagroup><metadata name=\"Title\">inside</metadata></metadatagroup></item>",
            1,
        )
    });
    for (label, input) in [
        ("object-metadatagroup", object_title),
        ("item-metadatagroup", item_title),
    ] {
        let (native, _) = compare(
            &runner,
            label,
            ("saved.3mf", &input),
            &["--export-3mf", "out.3mf"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{label}");
    }
}
