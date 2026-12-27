//! Bracket variables of the original Slic3r, `[name]` and `[name[name]]`
//! (`legacy_variable_expansion`, `PlaceholderParser.cpp:2364-2376`).

use super::super::{
    expression::ParseFailure,
    value::{Config, Value},
};

/// `keywords` (`PlaceholderParser.cpp:2553-2582`), which `identifier` rejects.
const KEYWORDS: [&str; 28] = [
    "and",
    "digits",
    "zdigits",
    "empty",
    "if",
    "int",
    "is_nil",
    "local",
    "else",
    "elsif",
    "endif",
    "false",
    "global",
    "interpolate_table",
    "min",
    "max",
    "random",
    "regex_replace",
    "filament_change",
    "repeat",
    "round",
    "floor",
    "ceil",
    "not",
    "one_of",
    "or",
    "size",
    "true",
];

const NOT_FOUND: &str = "Variable does not exist";

pub(super) struct Variable {
    name: String,
    index: Option<String>,
    offset: usize,
}

/// Parses the variable after the `[` that ends at `start`. The closing `]` is
/// expected only after the variable is expanded, so its failure is separate
/// from the variable; success is the offset behind that `]`.
pub(super) fn parse(
    text: &str,
    start: usize,
) -> Result<(Variable, Result<usize, ParseFailure>), ParseFailure> {
    let mut scanner = Scanner {
        text,
        position: start,
    };
    let (name, offset) = scanner.identifier("Expecting a legacy variable expansion format")?;
    scanner.skip()?;
    let index = if scanner.rest().starts_with(']') {
        None
    } else {
        scanner.literal('[')?;
        let (index, _) = scanner.identifier("Expecting an identifier.")?;
        scanner.literal(']')?;
        Some(index)
    };
    let end = scanner.literal(']').map(|()| scanner.position);
    Ok((
        Variable {
            name,
            index,
            offset,
        },
        end,
    ))
}

struct Scanner<'a> {
    text: &'a str,
    position: usize,
}

impl<'a> Scanner<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.position..]
    }

    /// `ascii_char_skipper_parser` (`PlaceholderParser.cpp:2127-2147`).
    fn skip(&mut self) -> Result<(), ParseFailure> {
        let rest = self.rest().trim_start_matches([' ', '\t', '\r', '\n']);
        self.position = self.text.len() - rest.len();
        if rest.starts_with(|character: char| !character.is_ascii()) {
            return Err(ParseFailure::evaluation(
                self.position,
                "Non-ASCII7 characters are only allowed inside text blocks and string literals, not inside code blocks.",
            ));
        }
        Ok(())
    }

    fn literal(&mut self, expected: char) -> Result<(), ParseFailure> {
        self.skip()?;
        if !self.rest().starts_with(expected) {
            return Err(self.expected("Expecting tag literal-char", self.position));
        }
        self.position += expected.len_utf8();
        Ok(())
    }

    /// The name and its offset; a failure points before the skipped whitespace.
    fn identifier(&mut self, message: &str) -> Result<(String, usize), ParseFailure> {
        let start = self.position;
        self.skip()?;
        let rest = self.rest();
        let name = &rest[..rest
            .find(|character: char| !character.is_ascii_alphanumeric() && character != '_')
            .unwrap_or(rest.len())];
        if name.is_empty()
            || name.starts_with(|character: char| character.is_ascii_digit())
            || KEYWORDS.contains(&name)
        {
            return Err(self.expected(message, start));
        }
        let offset = self.position;
        self.position += name.len();
        Ok((name.to_owned(), offset))
    }

    fn expected(&self, message: &str, offset: usize) -> ParseFailure {
        ParseFailure {
            message: message.to_owned(),
            offset,
            grammar: true,
        }
    }
}

impl Variable {
    pub(super) fn expand(&self, config: &Config, filament: usize) -> Result<String, ParseFailure> {
        let resolved = match &self.index {
            None => self.scalar(config, filament),
            Some(index) => self.indexed(config, index).map(|value| (value, false)),
        };
        resolved
            .map(|(value, is_scalar)| {
                if is_scalar {
                    value.as_legacy_scalar_string()
                } else {
                    value.as_legacy_string()
                }
            })
            .map_err(|(offset, message)| ParseFailure::evaluation(self.offset + offset, message))
    }

    /// `legacy_variable_expansion` (`PlaceholderParser.cpp:1037-1077`).
    fn scalar<'a>(
        &self,
        config: &'a Config,
        filament: usize,
    ) -> Result<(&'a Value, bool), (usize, &'static str)> {
        if let Some(value) = config.get(&self.name) {
            return if matches!(value, Value::Nil) {
                Err((
                    0,
                    "Trying to reference an undefined (nil) optional variable",
                ))
            } else {
                let is_scalar = !matches!(value, Value::List(_));
                element(value, filament).map(|resolved| (resolved, is_scalar))
            };
        }
        // The last underscore introduces an index.
        let (value, suffix) = self
            .name
            .rsplit_once('_')
            .and_then(|(base, suffix)| Some((config.get(base)?, suffix)))
            .ok_or((0, NOT_FOUND))?;
        if !matches!(value, Value::List(_)) {
            return Err((0, "Trying to index a scalar variable"));
        }
        let digits = suffix
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(suffix.len());
        let index = match &suffix[..digits] {
            "" => 0,
            number => number.parse().unwrap_or(usize::MAX),
        };
        if digits < suffix.len() {
            // The source moves the caret by the parsed number.
            return Err((index.min(self.name.len() - 1) + 1, "Invalid vector index"));
        }
        element(value, index).map(|resolved| (resolved, false))
    }

    /// `legacy_variable_expansion2` (`PlaceholderParser.cpp:1080-1124`).
    fn indexed<'a>(
        &self,
        config: &'a Config,
        index: &str,
    ) -> Result<&'a Value, (usize, &'static str)> {
        let value = config
            .get(&self.name)
            .or_else(|| config.get(self.name.strip_suffix('_')?))
            .ok_or((0, NOT_FOUND))?;
        if !matches!(value, Value::List(_)) {
            return Err((0, "Trying to index a scalar variable"));
        }
        let Value::Integer(index) = config.get(index).ok_or((0, NOT_FOUND))? else {
            return Err((0, "Indexing variable has to be integer"));
        };
        if *index < 0 && value.index(0).is_some() {
            return Err((0, "Negative vector index"));
        }
        element(value, *index as usize)
    }
}

fn element(value: &Value, index: usize) -> Result<&Value, (usize, &'static str)> {
    match value.index(index) {
        None => Err((0, "Indexing an empty vector variable")),
        Some(Value::Nil) => Err((
            0,
            "Trying to reference an undefined (nil) element of vector of optional values",
        )),
        Some(value) => Ok(value),
    }
}
