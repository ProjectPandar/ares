//! Variable reads of `unary_expression` (`variable_value`, `PlaceholderParser.cpp:1492-1502`).

use super::super::super::lexer::Token;
use super::super::super::value::{
    ResolveError, Value, resolve_scalar_variable, resolve_vector_element,
};
use super::super::deferred::{Deferred, Operand};
use super::Parser;
use crate::options::registry::{OptionValueKind as Kind, option_definition};

impl<'a> Parser<'a> {
    pub(super) fn lookup(&self, name: &str) -> Option<&'a Value> {
        self.config.resolve(name)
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
        let definition_kind = option_definition(name).map(|definition| definition.kind);
        let mut value = match self.lookup(name).cloned() {
            Some(value) => value,
            // Suppressed (inactive) branch: `variable_value` no-ops
            // while skipping (`PlaceholderParser.cpp:1348-1355`).
            None if self.suppressed > 0 => Value::Bool(false),
            None => {
                self.unknown_offset = Some(offset);
                return Err(format!("unknown placeholder: {name}"));
            }
        };
        let mut element_index = None;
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
        // type throws `:1204`.
        if !matches!(self.peek(), Some(Token::LeftBracket)) {
            self.scalarize_bare_vector(offset, definition_kind, &mut value, &mut element_index)?;
        }
        while self.take(Token::LeftBracket) {
            let (indexed, actual_index) = self.indexed(name, value)?;
            value = indexed;
            element_index = Some(actual_index);
        }
        if self.suppressed > 0 {
            return Ok(Operand::plain(value, offset));
        }
        value = self.resolve_brace_value(name, offset, (definition_kind, element_index), value)?;
        if let Err(message) = value.ensure_defined() {
            self.scalar_failure = Some((
                offset,
                "Trying to reference an undefined (nil) element of vector of optional values",
            ));
            return Err(message);
        }
        Ok(Operand {
            deferred: Deferred::of(&value),
            value,
            start: offset,
        })
    }

    fn scalarize_bare_vector(
        &mut self,
        offset: usize,
        definition_kind: Option<Kind>,
        value: &mut Value,
        element_index: &mut Option<usize>,
    ) -> Result<(), String> {
        let Value::List(values) = value else {
            return Ok(());
        };
        if values.is_empty() {
            return Ok(());
        }
        // `vector_element_to_expr` (`PlaceholderParser.cpp:1166-1211`):
        // a bare (non-indexed) vector reference only resolves for
        // float vectors — `size() == 1 ? get_at(0) :
        // get_at(get_extruder_id())` — while every other vector
        // type throws `:1204`.
        let supported = if definition_kind == Some(Kind::FloatsOrPercents) {
            values
                .iter()
                .all(|item| matches!(item, Value::Number(_) | Value::Percent(_) | Value::Nil))
        } else {
            values
                .iter()
                .all(|item| matches!(item, Value::Number(_) | Value::Nil))
        };
        if supported {
            let index = if values.len() == 1 { 0 } else { *self.filament };
            let element = values
                .get(index)
                .or_else(|| values.first())
                .cloned()
                .unwrap();
            *value = element;
            *element_index = Some(index);
            return Ok(());
        }
        if self.suppressed > 0 {
            // Suppressed (inactive) branch: `vector_element_to_expr`
            // no-ops while skipping (`PlaceholderParser.cpp:1092-1094`).
            *value = Value::Bool(false);
            return Ok(());
        }
        const MESSAGE: &str = "Referencing a vector variable when scalar is expected";
        self.scalar_failure = Some((offset, MESSAGE));
        Err(MESSAGE.to_owned())
    }

    fn resolve_brace_value(
        &mut self,
        name: &str,
        offset: usize,
        (definition_kind, element_index): (Option<Kind>, Option<usize>),
        value: Value,
    ) -> Result<Value, String> {
        if definition_kind == Some(Kind::FloatOrPercent) && !matches!(value, Value::List(_)) {
            return self.resolve_scalar(name, offset, &value);
        }
        if definition_kind == Some(Kind::Percent) && !matches!(value, Value::List(_)) {
            return Ok(match value {
                Value::Percent(number) => Value::Number(number),
                other => other,
            });
        }
        if matches!(
            definition_kind,
            Some(Kind::Percents | Kind::PercentsNullable)
        ) && element_index.is_some()
        {
            return Ok(match value {
                Value::Percent(number) => Value::Number(number),
                other => other,
            });
        }
        if matches!(definition_kind, Some(Kind::Enums | Kind::EnumsNullable))
            && element_index.is_some()
        {
            return Ok(match value {
                Value::Enum { index, .. } => Value::Integer(index),
                other => other,
            });
        }
        if definition_kind == Some(Kind::PointsGroups) && element_index.is_some() {
            const MESSAGE: &str = "Unsupported vector variable type";
            self.scalar_failure = Some((offset, MESSAGE));
            return Err(MESSAGE.to_owned());
        }
        if definition_kind != Some(Kind::FloatsOrPercents) {
            return Ok(value);
        }
        let Some(index) = element_index else {
            return Ok(value);
        };
        if matches!(value, Value::Nil) {
            const MESSAGE: &str =
                "Trying to reference an undefined (nil) element of vector of optional values";
            self.scalar_failure = Some((offset, MESSAGE));
            return Err(MESSAGE.to_owned());
        }
        self.resolve_vector(name, offset, &value, index)
    }

    fn resolve_scalar(
        &mut self,
        name: &str,
        offset: usize,
        value: &Value,
    ) -> Result<Value, String> {
        match resolve_scalar_variable(self.config, name, value, *self.filament) {
            Ok(value) => Ok(value),
            Err(ResolveError::Placeholder(message)) => {
                self.scalar_failure = Some((offset, message));
                Err(message.to_owned())
            }
            Err(ResolveError::Other(message)) => Err(message),
        }
    }

    fn resolve_vector(
        &mut self,
        name: &str,
        offset: usize,
        value: &Value,
        index: usize,
    ) -> Result<Value, String> {
        match resolve_vector_element(self.config, name, value, index, *self.filament) {
            Ok(value) => Ok(value),
            Err(ResolveError::Placeholder(message)) => {
                self.scalar_failure = Some((offset, message));
                Err(message.to_owned())
            }
            Err(ResolveError::Other(message)) => Err(message),
        }
    }

    // PlaceholderParser.cpp:1851–1856 points at the index expression itself.
    fn non_integer_index(&mut self, start: usize) -> String {
        self.fail((
            start,
            "Non-integer index is not allowed to address a vector variable.",
        ))
    }

    fn indexed(&mut self, name: &str, value: Value) -> Result<(Value, usize), String> {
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
            Some(index) => {
                let actual_index = match &value {
                    Value::List(values) if !values.is_empty() && index < values.len() => index,
                    Value::List(_) => 0,
                    _ => index,
                };
                let indexed = match value.index(index) {
                    Some(indexed) => indexed.clone(),
                    // Suppressed (inactive) branch: indexing failures
                    // no-op while skipping.
                    None if self.suppressed > 0 => Value::Bool(false),
                    None => return Err(format!("placeholder index out of range: {name}")),
                };
                (indexed, actual_index)
            }
            None => (Value::Bool(false), 0),
        })
    }
}
