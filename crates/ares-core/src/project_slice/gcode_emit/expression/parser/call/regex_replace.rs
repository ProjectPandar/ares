//! Boost `regex_replace` Perl-default compilation and `format_default`
//! replacement expansion (`PlaceholderParser.cpp:785-802`).

mod format;

pub(super) fn compile(pattern: &str) -> Result<regex::bytes::Regex, regex::Error> {
    regex::bytes::RegexBuilder::new(pattern)
        .unicode(false)
        .dot_matches_new_line(true)
        .multi_line(true)
        .build()
}

pub(super) fn expand(
    subject: &[u8],
    captures: &regex::bytes::Captures<'_>,
    replacement: &str,
) -> Vec<u8> {
    format::format(subject, captures, replacement.as_bytes())
}
