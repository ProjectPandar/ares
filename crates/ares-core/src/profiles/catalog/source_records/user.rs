use std::{borrow::Cow, sync::LazyLock};

use regex::Regex;

use super::{Catalog, ProfileDocument, Record};

/// Preset.cpp:1907–1932, 3888–3932: exact name, renamed_from, Generic library fallback.
pub(super) fn parent_position(catalog: &Catalog, record: &Record, name: &str) -> Option<usize> {
    parent_position_with(catalog, record, name, true)
}

fn parent_position_with(
    catalog: &Catalog,
    record: &Record,
    name: &str,
    auto_match: bool,
) -> Option<usize> {
    // Preset.cpp:3888–3910: exact name before the renamed_from map.
    let exact = catalog.parent_position(record, name);
    if exact.is_some() {
        return exact;
    }
    // PresetBundle.cpp:8485–8487 ignores malformed rename lists.
    let renamed = catalog
        .system_preset_renames(record.kind)
        .filter_map(Result::ok)
        .find_map(|(position, names)| names.iter().any(|old| old == name).then_some(position));
    if renamed.is_some() || !auto_match {
        return renamed;
    }
    parent_position_with(catalog, record, &generic_library_name(name)?, false)
}

/// Preset.cpp:3912–3932: one Generic library fallback. Upstream std::regex
/// works on bytes, so \b, \w and \s are ASCII only.
pub(in crate::profiles) fn generic_library_name(name: &str) -> Option<Cow<'_, str>> {
    static GENERIC: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:.*?(?-u:\b)(?:(?-u:\w)+_)?)(Generic)(?-u:\b)[\t-\r ]+([^@]+?)[\t-\r ]*(?:@.*)?$",
        )
        .unwrap()
    });
    name.contains("Generic")
        .then(|| GENERIC.replace(name, "Generic ${2} @System"))
}

/// Preset.cpp:1892–1898; Semver.hpp:64–71; deps_src/semver/semver.c:142–219.
pub(super) fn valid_version(document: &ProfileDocument) -> bool {
    let Some(version) = document
        .fields
        .get("version")
        .and_then(|value| value.token())
    else {
        return false;
    };
    let version = version.split('\0').next().unwrap();
    if version.len() > 255
        || !version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-+".contains(&byte))
    {
        return false;
    }
    let base = version
        .split('+')
        .next()
        .unwrap()
        .split('-')
        .next()
        .unwrap();
    let mut count = 0;
    for component in base.split('.') {
        count += 1;
        if component.len() > 50 || !component.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
    }
    (2..=4).contains(&count)
}
