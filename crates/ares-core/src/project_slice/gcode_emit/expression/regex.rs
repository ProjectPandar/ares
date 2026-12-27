//! Shared Boost.Regex default Perl-flag compilation for placeholder regex
//! operators (`PlaceholderParser.cpp:749-842`) and `regex_replace`.

use std::cell::RefCell;
use std::collections::HashMap;

pub(super) fn compile(pattern: &str) -> Result<regex::bytes::Regex, regex::Error> {
    regex::bytes::RegexBuilder::new(pattern)
        .unicode(false)
        .dot_matches_new_line(true)
        .multi_line(true)
        .build()
}

pub(super) fn compile_full(pattern: &str) -> Result<regex::bytes::Regex, regex::Error> {
    compile(&format!(r"\A(?:{pattern})\z"))
}

pub(super) fn is_full_match(pattern: &str, subject: &[u8]) -> Result<bool, regex::Error> {
    thread_local! {
        static CACHE: RefCell<HashMap<String, regex::bytes::Regex>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(compiled) = cache.get(pattern) {
            return Ok(compiled.is_match(subject));
        }
        let compiled = compile_full(pattern)?;
        let matched = compiled.is_match(subject);
        if cache.len() >= 64 {
            cache.clear();
        }
        cache.insert(pattern.to_owned(), compiled);
        Ok(matched)
    })
}
