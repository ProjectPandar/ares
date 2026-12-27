use super::{
    lexer::{LexError, NON_ASCII7_MESSAGE, tokenize},
    value::{Config, Value},
};

mod arithmetic;
mod comparison;
mod deferred;
mod functions;
mod parser;
mod regex;
mod type_check;

pub(super) use arithmetic::to_string;
pub(crate) use deferred::Operand;
use parser::Parser;

/// A located parse failure. `offset` is relative to the expression input
/// and feeds the line/caret report (`PlaceholderParser.cpp:1895-1939`).
pub(crate) struct ParseFailure {
    pub(crate) message: String,
    pub(crate) offset: usize,
    pub(crate) grammar: bool,
}

impl ParseFailure {
    pub(crate) fn evaluation(offset: usize, message: &str) -> Self {
        Self {
            message: message.to_owned(),
            offset,
            grammar: false,
        }
    }
}

pub(crate) enum PathError {
    Parse(ParseFailure),
    Other(String),
}

impl PathError {
    /// Names the failing expression in a message that has no caret report.
    pub(crate) fn in_expression(self, expression: &str) -> Self {
        match self {
            Self::Other(message) => Self::Other(format!("{message} in {expression}")),
            parse => parse,
        }
    }

    /// Moves the caret offset of a failure by `distance` bytes.
    pub(crate) fn shifted(self, distance: usize) -> Self {
        match self {
            Self::Parse(failure) => Self::Parse(ParseFailure {
                offset: failure.offset + distance,
                ..failure
            }),
            other => other,
        }
    }
}

/// Evaluates `input`; an unknown symbol fails with its message and identifier offset.
/// `filament` is the process call's extruder context: the bare-vector
/// auto-serialization of `vector_element_to_expr` selects
/// `get_at(get_extruder_id())` (`PlaceholderParser.cpp:1191-1201`).
pub(crate) fn evaluate_value(
    input: &str,
    config: &Config,
    filament: &mut usize,
) -> Result<Value, PathError> {
    operand(input, config, filament).map(|operand| operand.value)
}

/// An `{if}` or `{elsif}` condition (`bool_expr_eval`, `PlaceholderParser.cpp:2408`): it must be
/// a boolean (`evaluate_boolean`, `:604-612`).
pub(crate) fn evaluate_condition(
    input: &str,
    config: &Config,
    filament: &mut usize,
) -> Result<bool, PathError> {
    let operand = operand(input, config, filament)?;
    type_check::condition(&operand).map_err(type_failure)?;
    Ok(operand.value.as_bool())
}

/// The right-hand side assigned to an output variable, in the type of `variable`
/// (`scalar_variable_assign_scalar`, `PlaceholderParser.cpp:1396-1426`).
pub(crate) fn evaluate_assigned(
    input: &str,
    config: &Config,
    filament: &mut usize,
    variable: &Value,
) -> Result<Value, PathError> {
    let operand = operand(input, config, filament)?;
    type_check::assigned(variable, &operand).map_err(type_failure)
}

/// An element of a vector right-hand side, before it takes the type of the vector.
pub(crate) fn evaluate_operand(
    input: &str,
    config: &Config,
    filament: &mut usize,
) -> Result<Operand, PathError> {
    operand(input, config, filament)
}

/// `operand` in the type of `variable` (`scalar_variable_assign_scalar`, `:1396-1426`, and
/// `vector_variable_element_assign_scalar`, `:1428-1463`).
pub(crate) fn assigned_value(variable: &Value, operand: &Operand) -> Result<Value, PathError> {
    type_check::assigned(variable, operand).map_err(type_failure)
}

/// An element of an initializer list or of `repeat` in the type of `variable`.
pub(crate) fn element_value(variable: &Value, operand: &Operand) -> Result<Value, PathError> {
    type_check::element(variable, operand).map_err(type_failure)
}

/// The count of `repeat` (`evaluate_count`, `:1387-1394`).
pub(crate) fn element_count(operand: &Operand) -> Result<usize, PathError> {
    type_check::count(operand).map_err(type_failure)
}

fn type_failure((offset, message): type_check::Failure) -> PathError {
    PathError::Parse(ParseFailure::evaluation(offset, message))
}

fn operand(
    input: &str,
    config: &Config,
    filament: &mut usize,
) -> Result<deferred::Operand, PathError> {
    let (tokens, offsets) = tokenize(input).map_err(|error| match error {
        LexError::NonAscii7(offset) => type_failure((offset, NON_ASCII7_MESSAGE)),
        LexError::Message(message) => PathError::Other(message),
    })?;
    let mut parser = Parser::new(tokens, offsets, config, filament);
    match parser.parse_or() {
        Ok(operand) if parser.index == parser.tokens.len() => Ok(operand),
        Ok(_) => Err(PathError::Other(format!(
            "unexpected token in expression: {input}"
        ))),
        Err(error) => {
            if let Some(failure) = parser.scalar_failure {
                return Err(type_failure(failure));
            }
            if let Some(offset) = parser.expected_offset(input.len()) {
                return Err(PathError::Parse(ParseFailure {
                    message: error,
                    offset,
                    grammar: true,
                }));
            }
            match parser.unknown_offset {
                Some(offset) => Err(type_failure((offset, "Not a variable name"))),
                None => Err(PathError::Other(error)),
            }
        }
    }
}

/// Evaluates the index of an assigned vector element under the brace variable semantics.
pub(crate) fn evaluate(
    input: &str,
    config: &Config,
    filament: &mut usize,
) -> Result<Value, String> {
    let (tokens, offsets) = tokenize(input).map_err(|error| match error {
        LexError::NonAscii7(_) => NON_ASCII7_MESSAGE.to_owned(),
        LexError::Message(message) => message,
    })?;
    let mut parser = Parser::new(tokens, offsets, config, filament);
    let value = parser.parse_or()?.value;
    if parser.index != parser.tokens.len() {
        return Err(format!("unexpected token in expression: {input}"));
    }
    Ok(value)
}
