use super::super::lexer::Token;
use super::super::value::{Config, Value};
use super::arithmetic::{Arithmetic, arithmetic};
use super::comparison;
use super::deferred::{self, Operand};
use super::functions::is_function_keyword;
use super::type_check::{self, Failure};

mod call;
mod string_escape;
mod variable;

pub(super) struct Parser<'a> {
    pub(super) tokens: Vec<Token>,
    /// Byte offset of each token in the expression input.
    offsets: Vec<usize>,
    pub(super) index: usize,
    config: &'a Config,
    filament: &'a mut usize,
    /// Byte offset of the identifier whose resolution failed, captured at
    /// the unknown-variable throw site for the caret report.
    pub(super) unknown_offset: Option<usize>,
    /// `(offset, message)` of a scalar-context violation or a deferred
    /// operand, captured at the throw site for the line/caret report.
    pub(super) scalar_failure: Option<(usize, &'static str)>,
    expected_token: Option<usize>,
    /// Depth of inactive ternary branches being parsed: evaluation failures
    /// inside them are skipped, not reported (upstream `skipping()`,
    /// `PlaceholderParser.cpp:851-871,1997-2006`).
    suppressed: u32,
}

impl Parser<'_> {
    pub(super) fn parse_or(&mut self) -> Result<Operand, String> {
        let mut value = self.parse_and()?;
        while self.take(Token::Or) {
            let right = self.parse_and()?;
            self.reject_deferred(&[&value, &right])?;
            self.check(type_check::logical(&value, &right))?;
            let result = value.value.as_bool() || right.value.as_bool();
            value = Operand::plain(Value::Bool(result), value.start);
        }
        if self.take(Token::Question) {
            self.check(type_check::condition(&value))?;
            let condition = value.value.as_bool();
            // `conditional_expression` suppresses the inactive branch's
            // evaluation (`PlaceholderParser.cpp:2215-2221`): parse it for
            // structure, skip its failures, keep only the selected arm.
            let when_true = self.parse_branch(condition)?;
            if !self.take(Token::Colon) {
                return Err("expected colon in conditional expression".to_owned());
            }
            let when_false = self.parse_branch(!condition)?;
            value = if condition { when_true } else { when_false };
        }
        Ok(value)
    }

    /// Parses one ternary branch. Inside the inactive branch every
    /// evaluation action no-ops, mirroring upstream's `m_depth_suppressed`
    /// (`PlaceholderParser.cpp:851-871`); grammar failures still propagate.
    fn parse_branch(&mut self, active: bool) -> Result<Operand, String> {
        if active {
            return self.parse_or();
        }
        self.suppressed += 1;
        let branch = self.parse_or();
        self.suppressed -= 1;
        branch
    }

    fn parse_and(&mut self) -> Result<Operand, String> {
        let mut value = self.parse_compare()?;
        while self.take(Token::And) {
            let right = self.parse_compare()?;
            self.reject_deferred(&[&value, &right])?;
            self.check(type_check::logical(&value, &right))?;
            let result = value.value.as_bool() && right.value.as_bool();
            value = Operand::plain(Value::Bool(result), value.start);
        }
        Ok(value)
    }

    fn parse_compare(&mut self) -> Result<Operand, String> {
        let left = self.parse_add()?;
        let comparison = match self.peek() {
            Some(Token::Eq) => Some(Token::Eq),
            Some(Token::NotEq) => Some(Token::NotEq),
            Some(Token::RegexMatch) => Some(Token::RegexMatch),
            Some(Token::RegexNotMatch) => Some(Token::RegexNotMatch),
            Some(Token::Lt) => Some(Token::Lt),
            Some(Token::Le) => Some(Token::Le),
            Some(Token::Gt) => Some(Token::Gt),
            Some(Token::Ge) => Some(Token::Ge),
            _ => None,
        };
        let Some(comparison) = comparison else {
            return Ok(left);
        };
        self.index += 1;
        let right = self.parse_add()?;
        let result = if matches!(comparison, Token::RegexMatch | Token::RegexNotMatch) {
            self.regex_compare(&left, &right, comparison)?
        } else {
            // `compare_op` (`PlaceholderParser.cpp:628-629`) rejects deferred operands.
            self.reject_deferred(&[&left, &right])?;
            match comparison::compare(&left.value, &right.value, comparison) {
                Ok(result) => result,
                // Suppressed (inactive) branch: `compare_op` no-ops on
                // skipped values (`:558-562`).
                Err(_) if self.suppressed > 0 => {
                    return Ok(Operand::plain(Value::Bool(false), left.start));
                }
                Err(message) => return Err(self.fail((left.start, message))),
            }
        };
        Ok(Operand::plain(Value::Bool(result), left.start))
    }

    fn regex_compare(
        &mut self,
        left: &Operand,
        right: &Operand,
        comparison: Token,
    ) -> Result<bool, String> {
        // `regex_op` (`PlaceholderParser.cpp:754-782`) rejects a deferred or non-string subject.
        self.reject_deferred(&[left])?;
        let Value::String(subject) = &left.value else {
            if self.suppressed > 0 {
                return Ok(false);
            }
            return Err(self.fail((
                left.start,
                "Left hand side of a regex match must be a string.",
            )));
        };
        let matched = match regex_is_match(&right.value.as_string(), subject.as_bytes()) {
            Ok(matched) => matched,
            // Suppressed (inactive) branch: `regex_op` no-ops while
            // skipping (`PlaceholderParser.cpp:687-691`).
            Err(_) if self.suppressed > 0 => return Ok(false),
            Err(error) => return Err(format!("invalid regex: {error}")),
        };
        Ok(if comparison == Token::RegexMatch {
            matched
        } else {
            !matched
        })
    }

    fn parse_add(&mut self) -> Result<Operand, String> {
        let mut value = self.parse_mul()?;
        loop {
            let operation = if self.take(Token::Plus) {
                Arithmetic::Add
            } else if self.take(Token::Minus) {
                Arithmetic::Subtract
            } else {
                return Ok(value);
            };
            let right = self.parse_mul()?;
            value = self.operate(value, right, operation)?;
        }
    }

    fn parse_mul(&mut self) -> Result<Operand, String> {
        let mut value = self.parse_unary()?;
        loop {
            let operation = if self.take(Token::Star) {
                Arithmetic::Multiply
            } else if self.take(Token::Slash) {
                Arithmetic::Divide
            } else if self.take(Token::Percent) {
                Arithmetic::Remainder
            } else {
                return Ok(value);
            };
            let right = self.parse_unary()?;
            value = self.operate(value, right, operation)?;
        }
    }

    /// `arithmetic` with inactive-branch suppression: upstream's operators
    /// no-op on skipped values (`PlaceholderParser.cpp:435-530`).
    fn operate(
        &mut self,
        left: Operand,
        right: Operand,
        operation: Arithmetic,
    ) -> Result<Operand, String> {
        if matches!(operation, Arithmetic::Add)
            && let Some(start) = deferred::addition_failure(&left, &right)
        {
            self.check(Err((start, deferred::MESSAGE)))?;
        }
        self.check(type_check::arithmetic(&left, &right, operation))?;
        let deferred = deferred::sum(&left, &right, operation);
        let start = left.start;
        match arithmetic(left.value, right.value, operation) {
            Ok(value) => Ok(Operand {
                value,
                deferred,
                start,
            }),
            // Suppressed (inactive) branch: a dummy that is never selected.
            Err(_) if self.suppressed > 0 => Ok(Operand::plain(Value::Bool(false), start)),
            Err(error) => Err(error),
        }
    }

    fn parse_unary(&mut self) -> Result<Operand, String> {
        if self.take(Token::Not) {
            let start = self.offsets[self.index - 1];
            let operand = self.parse_unary()?;
            self.check(type_check::inversion(&operand))?;
            return Ok(Operand::plain(Value::Bool(!operand.value.as_bool()), start));
        }
        if self.take(Token::Plus) {
            let start = self.offsets[self.index - 1];
            return Ok(Operand {
                start,
                ..self.parse_unary()?
            });
        }
        if self.take(Token::Minus) {
            let start = self.offsets[self.index - 1];
            let operand = self.parse_unary()?;
            self.check(type_check::negation(&operand))?;
            let value = match operand.value.scalar() {
                Value::Integer(value) => Value::Integer(-value),
                Value::Number(value) => Value::Number(-value),
                // Suppressed (inactive) branch: `unary_minus` no-ops on
                // skipped values (`PlaceholderParser.cpp:335-340`).
                _ => Value::Bool(false),
            };
            return Ok(Operand::plain(value, start));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Operand, String> {
        let token = self.next().ok_or("expression ended unexpectedly")?;
        let start = self.offsets[self.index - 1];
        let value = match token {
            Token::Integer(value) => Value::Integer(value),
            Token::Number(value) => Value::Number(value),
            Token::Bool(value) => Value::Bool(value),
            Token::Regex(value) => Value::String(value),
            Token::String(raw) if self.suppressed > 0 => Value::String(raw),
            Token::String(raw) => Value::String(
                string_escape::unescape(&raw, start).map_err(|failure| self.fail(failure))?,
            ),
            Token::Ident(name, offset) => {
                return if is_function_keyword(&name) && self.take(Token::Left) {
                    self.call(&name, start)
                } else {
                    self.variable(&name, offset)
                };
            }
            Token::Left => return self.parenthesized(start),
            _ => return Err("primary expression expected".to_owned()),
        };
        Ok(Operand::plain(value, start))
    }

    /// A parenthesized expression keeps its deferred state; a tuple is a plain list.
    fn parenthesized(&mut self, start: usize) -> Result<Operand, String> {
        let first = self.parse_or()?;
        if !self.take(Token::Comma) {
            if !self.take(Token::Right) {
                return Err("expected closing parenthesis".to_owned());
            }
            return Ok(Operand { start, ..first });
        }
        let mut values = vec![first.value];
        loop {
            values.push(self.parse_or()?.value);
            if self.take(Token::Right) {
                return Ok(Operand::plain(Value::List(values), start));
            }
            if !self.take(Token::Comma) {
                return Err("expected comma in tuple".to_owned());
            }
        }
    }

    /// `throw_if_deferred` (`PlaceholderParser.cpp:884-888`) on each operand in order;
    /// upstream skips it inside an inactive branch.
    fn reject_deferred(&mut self, operands: &[&Operand]) -> Result<(), String> {
        let result =
            deferred::first(operands).map_or(Ok(()), |start| Err((start, deferred::MESSAGE)));
        self.check(result)
    }

    /// Reports a failed check; upstream evaluates nothing inside an inactive branch.
    fn check(&mut self, result: Result<(), Failure>) -> Result<(), String> {
        match result {
            Err(failure) if self.suppressed == 0 => Err(self.fail(failure)),
            _ => Ok(()),
        }
    }

    /// Reports `message` at the operand start for the line/caret report.
    fn fail(&mut self, (start, message): Failure) -> String {
        self.scalar_failure = Some((start, message));
        message.to_owned()
    }

    fn expect(&mut self, tag: &'static str) -> String {
        self.expected_token = Some(self.index);
        format!("Expecting tag {tag}")
    }

    pub(super) fn expected_offset(&self, end: usize) -> Option<usize> {
        self.expected_token
            .map(|token| self.offsets.get(token).copied().unwrap_or(end))
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.index)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.index).cloned();
        self.index += usize::from(token.is_some());
        token
    }

    fn take(&mut self, expected: Token) -> bool {
        if self.peek() == Some(&expected) {
            self.index += 1;
            true
        } else {
            false
        }
    }
}

impl<'a> Parser<'a> {
    pub(super) fn new(
        tokens: Vec<Token>,
        offsets: Vec<usize>,
        config: &'a Config,
        filament: &'a mut usize,
    ) -> Self {
        Self {
            tokens,
            offsets,
            index: 0,
            config,
            filament,
            unknown_offset: None,
            scalar_failure: None,
            expected_token: None,
            suppressed: 0,
        }
    }
}

fn regex_is_match(pattern: &str, subject: &[u8]) -> Result<bool, regex::Error> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static CACHE: RefCell<HashMap<String, regex::bytes::Regex>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(compiled) = cache.get(pattern) {
            return Ok(compiled.is_match(subject));
        }
        let compiled = regex::bytes::Regex::new(&format!("^(?s-u:{pattern})$"))?;
        let matched = compiled.is_match(subject);
        if cache.len() >= 64 {
            cache.clear();
        }
        cache.insert(pattern.to_owned(), compiled);
        Ok(matched)
    })
}
