//! Variable reads of `unary_expression` (`variable_value`, `PlaceholderParser.cpp:1492-1502`).

use super::super::super::lexer::Token;
use super::super::super::value::{Config, Value};
use super::super::ParsePath;
use super::super::deferred::{Deferred, Operand};
use super::Parser;

impl<'a> Parser<'a> {
    pub(super) fn lookup(&self, name: &str) -> Option<&'a Value> {
        match self.path {
            ParsePath::Brace => self.config.resolve(name),
            ParsePath::Legacy => self.config.get(name),
        }
    }

    /// `is_nil_test` reads a `variable_reference`, not a converted expression
    /// (`PlaceholderParser.cpp:1504-1521,2538-2545`).
    pub(super) fn is_nil(&mut self) -> Result<bool, String> {
        let Some(Token::Ident(name, offset)) = self.peek().cloned() else {
            return Err(self.expect("variable reference"));
        };
        self.index += 1;
        let value = self.lookup(&name);
        if value.is_none() && self.suppressed == 0 {
            self.unknown_offset = Some(offset);
            return Err(format!("unknown placeholder: {name}"));
        }
        let index = if self.take(Token::LeftBracket) {
            let operand = self.parse_add()?;
            let index = match operand.value {
                Value::Integer(index) => usize::try_from(index.max(0)).unwrap_or(usize::MAX),
                _ if self.suppressed > 0 => 0,
                _ => {
                    return Err(self.non_integer_index(operand.start));
                }
            };
            if !self.take(Token::RightBracket) {
                return Err("expected closing index bracket".to_owned());
            }
            Some(index)
        } else {
            None
        };
        if !self.take(Token::Right) {
            return Err("expected closing parenthesis".to_owned());
        }
        if self.suppressed > 0 {
            return Ok(false);
        }
        let value = value.unwrap();
        let element = if matches!(value, Value::List(_)) {
            let index = index.ok_or_else(|| {
                self.fail((
                    offset,
                    "Referencing a vector variable when scalar is expected",
                ))
            })?;
            value
                .index(index)
                .ok_or_else(|| self.fail((offset, "Indexing an empty vector variable")))?
        } else {
            value
        };
        Ok(matches!(element, Value::Nil))
    }

    /// Resolves the variable `name` at byte `offset`, with its optional indices, and marks a
    /// value that holds a deferred placeholder (`mark_deferred`, `:1499`).
    pub(super) fn variable(&mut self, name: &str, offset: usize) -> Result<Operand, String> {
        let mut resolved = self.lookup(name).cloned();
        if resolved.is_none() && self.path == ParsePath::Legacy && self.tokens.len() == 1 {
            resolved = legacy_vector_suffix(self.config, name)
                .map_err(|message| {
                    self.scalar_failure = Some((offset, message));
                    message.to_owned()
                })?
                .cloned();
        }
        let mut value = match resolved {
            Some(value) => value,
            // Suppressed (inactive) branch: `variable_value` no-ops
            // while skipping (`PlaceholderParser.cpp:1348-1355`).
            None if self.suppressed > 0 => Value::Bool(false),
            None => {
                self.unknown_offset = Some(offset);
                return Err(format!("unknown placeholder: {name}"));
            }
        };
        if matches!(&value, Value::List(values) if values.is_empty()) {
            if self.suppressed > 0 {
                value = Value::Bool(false);
            } else {
                self.scalar_failure = Some((offset, "Indexing an empty vector variable"));
                return Err("Indexing an empty vector variable".to_owned());
            }
        }
        // `vector_element_to_expr` (`PlaceholderParser.cpp:1166-1211`):
        // a bare (non-indexed) vector reference only resolves for
        // float vectors — `size() == 1 ? get_at(0) :
        // get_at(get_extruder_id())` — while every other vector
        // type throws `:1204`. The legacy `[var]` spelling keeps
        // whole-vector expansion (`:915`).
        if self.path == ParsePath::Brace
            && !matches!(self.peek(), Some(Token::LeftBracket))
            && let Value::List(values) = &value
            && !values.is_empty()
        {
            if values
                .iter()
                .all(|item| matches!(item, Value::Number(_) | Value::Nil))
            {
                value = values
                    .get(self.filament)
                    .or_else(|| values.first())
                    .cloned()
                    .unwrap();
            } else if self.suppressed > 0 {
                // Suppressed (inactive) branch:
                // `vector_element_to_expr` no-ops while skipping
                // (`PlaceholderParser.cpp:1092-1094`).
                value = Value::Bool(false);
            } else {
                self.scalar_failure = Some((
                    offset,
                    "Referencing a vector variable when scalar is expected",
                ));
                return Err("Referencing a vector variable when scalar is expected".to_owned());
            }
        }
        while self.take(Token::LeftBracket) {
            value = self.indexed(name, value)?;
        }
        if self.suppressed > 0 {
            return Ok(Operand::plain(value, offset));
        }
        value.ensure_defined()?;
        Ok(Operand {
            deferred: Deferred::of(&value),
            value,
            start: offset,
        })
    }

    // PlaceholderParser.cpp:1851–1856 points at the index expression itself.
    fn non_integer_index(&mut self, start: usize) -> String {
        self.fail((
            start,
            "Non-integer index is not allowed to address a vector variable.",
        ))
    }

    fn indexed(&mut self, name: &str, value: Value) -> Result<Value, String> {
        let operand = self.parse_or()?;
        let index = match operand.value.as_number() {
            Some(number) => Some(number as usize),
            // Suppressed (inactive) branch: `evaluate_index`
            // no-ops while skipping (`:1699-1703`).
            None if self.suppressed > 0 => None,
            None => return Err(self.non_integer_index(operand.start)),
        };
        if !self.take(Token::RightBracket) {
            return Err("expected closing index bracket".to_owned());
        }
        Ok(match index {
            Some(index) => match value.index(index) {
                Some(indexed) => indexed.clone(),
                // Suppressed (inactive) branch: indexing failures
                // no-op while skipping.
                None if self.suppressed > 0 => Value::Bool(false),
                None => return Err(format!("placeholder index out of range: {name}")),
            },
            None => Value::Bool(false),
        })
    }
}

// PlaceholderParser.cpp:1046-1076: the final underscore introduces an index
// only when the standalone legacy identifier did not resolve as written.
fn legacy_vector_suffix<'a>(
    config: &'a Config,
    name: &str,
) -> Result<Option<&'a Value>, &'static str> {
    let Some((base, suffix)) = name.rsplit_once('_') else {
        return Ok(None);
    };
    if suffix.is_empty() || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(None);
    }
    let Some(value) = config.get(base) else {
        return Ok(None);
    };
    if !matches!(value, Value::List(_)) {
        return Err("Trying to index a scalar variable");
    }
    let index = suffix.parse().unwrap_or(usize::MAX);
    let element = value
        .index(index)
        .ok_or("Indexing an empty vector variable")?;
    if matches!(element, Value::Nil) {
        return Err("Trying to reference an undefined (nil) element of vector of optional values");
    }
    Ok(Some(element))
}
