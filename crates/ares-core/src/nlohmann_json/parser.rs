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
    let value = parser.parse_value()?;
    if strict && parser.get_token() != Token::EndOfInput {
        return Err(parser.error(Token::EndOfInput, "value"));
    }
    Ok(value)
}

struct Parser<'a, 'b> {
    lexer: &'a mut Lexer<'b>,
    last_token: Token,
}

impl Parser<'_, '_> {
    fn get_token(&mut self) -> Token {
        self.last_token = self.lexer.scan();
        self.last_token
    }

    fn parse_value(&mut self) -> Result<Value, Error> {
        match self.last_token {
            Token::BeginObject => self.parse_object(),
            Token::BeginArray => self.parse_array(),
            Token::ValueFloat => {
                let number = self.lexer.number_float();
                if !number.is_finite() {
                    return Err(Error::new(format!(
                        "[json.exception.out_of_range.406] number overflow parsing '{}'",
                        self.lexer.token_string()
                    )));
                }
                Ok(Value::Float(number))
            }
            Token::LiteralFalse => Ok(Value::Bool(false)),
            Token::LiteralNull => Ok(Value::Null),
            Token::LiteralTrue => Ok(Value::Bool(true)),
            Token::ValueInteger => Ok(Value::Int(self.lexer.number_integer())),
            Token::ValueString => Ok(Value::String(self.lexer.take_string())),
            Token::ValueUnsigned => Ok(Value::UInt(self.lexer.number_unsigned())),
            Token::ParseError => Err(self.error(Token::Uninitialized, "value")),
            _ => Err(self.error(Token::LiteralOrValue, "value")),
        }
    }

    fn parse_object(&mut self) -> Result<Value, Error> {
        let mut map = BTreeMap::new();
        if self.get_token() == Token::EndObject {
            return Ok(Value::Object(map));
        }
        if self.last_token != Token::ValueString {
            return Err(self.error(Token::ValueString, "object key"));
        }
        let key = self.lexer.take_string();
        if self.get_token() != Token::NameSeparator {
            return Err(self.error(Token::NameSeparator, "object separator"));
        }
        self.get_token();
        let value = self.parse_value()?;
        map.insert(key, value);
        loop {
            if self.get_token() == Token::ValueSeparator {
                if self.get_token() != Token::ValueString {
                    return Err(self.error(Token::ValueString, "object key"));
                }
                let key = self.lexer.take_string();
                if self.get_token() != Token::NameSeparator {
                    return Err(self.error(Token::NameSeparator, "object separator"));
                }
                self.get_token();
                let value = self.parse_value()?;
                map.insert(key, value);
                continue;
            }
            if self.last_token == Token::EndObject {
                return Ok(Value::Object(map));
            }
            return Err(self.error(Token::EndObject, "object"));
        }
    }

    fn parse_array(&mut self) -> Result<Value, Error> {
        let mut items = Vec::new();
        if self.get_token() == Token::EndArray {
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            if self.get_token() == Token::ValueSeparator {
                self.get_token();
                continue;
            }
            if self.last_token == Token::EndArray {
                return Ok(Value::Array(items));
            }
            return Err(self.error(Token::EndArray, "array"));
        }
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
