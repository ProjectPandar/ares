//! Port of `nlohmann::detail::parser` diagnostics (json.hpp 3.10.4).

use std::collections::BTreeMap;

use super::Token;
use super::lexer::Lexer;
use super::{Error, Value};

pub(crate) fn parse(lexer: &mut Lexer<'_>, strict: bool) -> Result<Value, Error> {
    let mut parser = Parser {
        lexer,
        last_token: Token::Uninitialized,
    };
    parser.get_token();
    parser.parse_document(strict)
}

struct Parser<'a, 'b> {
    lexer: &'a mut Lexer<'b>,
    last_token: Token,
}

enum Frame {
    Array(Vec<Value>),
    Object {
        map: BTreeMap<String, Value>,
        key: Option<String>,
    },
}

enum State {
    Value,
    ObjectKey,
}

enum Attached {
    Value(Value),
    NextValue,
    Root(Value),
}

impl Parser<'_, '_> {
    fn get_token(&mut self) -> Token {
        self.last_token = self.lexer.scan();
        self.last_token
    }

    fn parse_document(&mut self, strict: bool) -> Result<Value, Error> {
        let mut stack: Vec<Frame> = Vec::new();
        let mut state = State::Value;
        loop {
            let Some(mut value) = self.next_value(&mut stack, &mut state)? else {
                continue;
            };
            loop {
                match self.attach_value(&mut stack, value, &mut state, strict)? {
                    Attached::Value(next) => value = next,
                    Attached::NextValue => break,
                    Attached::Root(root) => return Ok(root),
                }
            }
        }
    }

    fn next_value(
        &mut self,
        stack: &mut Vec<Frame>,
        state: &mut State,
    ) -> Result<Option<Value>, Error> {
        match state {
            State::Value => self.parse_value(stack, state),
            State::ObjectKey => {
                self.parse_object_key(stack)?;
                *state = State::Value;
                Ok(None)
            }
        }
    }

    fn attach_value(
        &mut self,
        stack: &mut Vec<Frame>,
        value: Value,
        state: &mut State,
        strict: bool,
    ) -> Result<Attached, Error> {
        let Some(parent) = stack.pop() else {
            if strict && self.get_token() != Token::EndOfInput {
                return Err(self.error(Token::EndOfInput, "value"));
            }
            return Ok(Attached::Root(value));
        };
        match parent {
            Frame::Array(mut items) => {
                items.push(value);
                match self.get_token() {
                    Token::ValueSeparator => {
                        self.get_token();
                        *state = State::Value;
                        stack.push(Frame::Array(items));
                        Ok(Attached::NextValue)
                    }
                    Token::EndArray => Ok(Attached::Value(Value::Array(items))),
                    _ => Err(self.error(Token::EndArray, "array")),
                }
            }
            Frame::Object { mut map, key } => {
                map.insert(key.expect("object member key"), value);
                match self.get_token() {
                    Token::ValueSeparator => {
                        self.get_token();
                        *state = State::ObjectKey;
                        stack.push(Frame::Object { map, key: None });
                        Ok(Attached::NextValue)
                    }
                    Token::EndObject => Ok(Attached::Value(Value::Object(map))),
                    _ => Err(self.error(Token::EndObject, "object")),
                }
            }
        }
    }

    fn parse_value(
        &mut self,
        stack: &mut Vec<Frame>,
        state: &mut State,
    ) -> Result<Option<Value>, Error> {
        match self.last_token {
            Token::BeginObject => {
                let map = BTreeMap::new();
                self.get_token();
                if self.last_token == Token::EndObject {
                    return Ok(Some(Value::Object(map)));
                }
                stack.push(Frame::Object { map, key: None });
                *state = State::ObjectKey;
                Ok(None)
            }
            Token::BeginArray => {
                let items = Vec::new();
                self.get_token();
                if self.last_token == Token::EndArray {
                    return Ok(Some(Value::Array(items)));
                }
                stack.push(Frame::Array(items));
                Ok(None)
            }
            Token::ValueFloat => {
                let number = self.lexer.number_float();
                if !number.is_finite() {
                    return Err(Error::new(format!(
                        "[json.exception.out_of_range.406] number overflow parsing '{}'",
                        self.lexer.token_string()
                    )));
                }
                Ok(Some(Value::Float(number)))
            }
            Token::LiteralFalse => Ok(Some(Value::Bool(false))),
            Token::LiteralNull => Ok(Some(Value::Null)),
            Token::LiteralTrue => Ok(Some(Value::Bool(true))),
            Token::ValueInteger => Ok(Some(Value::Int(self.lexer.number_integer()))),
            Token::ValueString => Ok(Some(Value::String(self.lexer.take_string()))),
            Token::ValueUnsigned => Ok(Some(Value::UInt(self.lexer.number_unsigned()))),
            Token::ParseError => Err(self.error(Token::Uninitialized, "value")),
            _ => Err(self.error(Token::LiteralOrValue, "value")),
        }
    }

    fn parse_object_key(&mut self, stack: &mut [Frame]) -> Result<(), Error> {
        if self.last_token != Token::ValueString {
            return Err(self.error(Token::ValueString, "object key"));
        }
        let key = self.lexer.take_string();
        if let Some(Frame::Object { key: slot, .. }) = stack.last_mut() {
            *slot = Some(key);
        }
        if self.get_token() != Token::NameSeparator {
            return Err(self.error(Token::NameSeparator, "object separator"));
        }
        self.get_token();
        Ok(())
    }

    fn exception_message(&self, expected: Token, context: &str) -> String {
        let mut message = String::from("syntax error ");
        if !context.is_empty() {
            message.push_str("while parsing ");
            message.push_str(context);
            message.push(' ');
        }
        message.push_str("- ");
        if self.last_token == Token::ParseError {
            message.push_str(self.lexer.error_message());
            message.push_str("; last read: '");
            message.push_str(&self.lexer.token_string());
            message.push('\'');
        } else {
            message.push_str("unexpected ");
            message.push_str(self.last_token.name());
        }
        if expected != Token::Uninitialized {
            message.push_str("; expected ");
            message.push_str(expected.name());
        }
        message
    }

    fn error(&self, expected: Token, context: &str) -> Error {
        let (line, column) = self.lexer.position();
        Error::new(format!(
            "[json.exception.parse_error.101] parse error at line {line}, column {column}: {}",
            self.exception_message(expected, context)
        ))
    }
}
