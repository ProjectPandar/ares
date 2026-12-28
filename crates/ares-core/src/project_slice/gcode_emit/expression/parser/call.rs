//! Function keyword calls of `unary_expression` (`PlaceholderParser.cpp:2477-2499`).

use super::super::super::lexer::Token;
use super::super::super::value::Value;
use super::super::arithmetic::to_string;
use super::super::deferred::{Deferred, Operand};
use super::super::functions::{InterpolateTableError, function, interpolate_table};
use super::super::type_check;
use super::{Parser, regex_is_match};

#[derive(Clone, Copy)]
enum PatternKind {
    Exact,
    DynamicRegex,
    LiteralRegex,
}

impl Parser<'_> {
    /// Parses the arguments after `name(` and applies the function.
    pub(super) fn call(&mut self, name: &str, start: usize) -> Result<Operand, String> {
        if name == "is_nil" {
            return Ok(Operand::plain(Value::Bool(self.is_nil()?), start));
        }
        if name == "one_of" {
            return Ok(Operand::plain(Value::Bool(self.one_of()?), start));
        }
        // PlaceholderParser.cpp:1871-1879,2484: `filament_change(expr)` updates
        // the current filament index for this template invocation and emits "".
        if name == "filament_change" {
            return self.filament_change(start);
        }
        // PlaceholderParser.cpp:785-802,1882-1886,2489-2490:
        // `regex_replace(subject, /pattern/, replacement)`.
        if name == "regex_replace" {
            return self.regex_replace();
        }
        // PlaceholderParser.cpp:1687,2333: size takes an unindexed
        // vector variable, not a scalar or an arbitrary expression.
        if name == "size" {
            let Some(Token::Ident(variable, _)) = self.next() else {
                return Err("parameter of size() is not a vector variable".to_owned());
            };
            if !self.take(Token::Right) {
                return Err("parameter of size() is not a vector variable".to_owned());
            }
            let value = match self.lookup(&variable) {
                Some(Value::List(values)) => Value::Integer(values.len() as i64),
                // Suppressed (inactive) branch: resolution no-ops
                // while skipping; a non-identifier argument or a
                // missing `)` stays a grammar failure.
                _ if self.suppressed > 0 => Value::Bool(false),
                _ => return Err("parameter of size() is not a vector variable".to_owned()),
            };
            return Ok(Operand::plain(value, start));
        }
        // PlaceholderParser.cpp:2333,1830-1840: `empty(vector)` is true iff
        // the bare reference names an empty vector.
        if name == "empty" {
            return Ok(Operand::plain(self.empty()?, start));
        }
        let (args, starts) = self.arguments()?;
        self.check(type_check::arguments(name, &args))?;
        let args = args.into_iter().map(|arg| arg.value).collect::<Vec<_>>();
        let value = if name == "interpolate_table" {
            self.interpolate_table(&args, &starts)?
        } else {
            match function(name, args, self.config) {
                Ok(value) => value,
                // Suppressed (inactive) branch: function actions no-op
                // on skipped values (`PlaceholderParser.cpp:617-668`).
                Err(_) if self.suppressed > 0 => Value::Bool(false),
                Err(error) => return Err(error),
            }
        };
        Ok(Operand::plain(value, start))
    }

    fn filament_change(&mut self, start: usize) -> Result<Operand, String> {
        let param = self.parse_or()?;
        if !self.take(Token::Right) {
            return Err("expected closing parenthesis".to_owned());
        }
        if self.suppressed == 0 {
            self.reject_deferred(&[&param])?;
            let id = match param.value.scalar() {
                Value::Integer(value) => *value as usize,
                Value::Number(value) => (*value as i32) as usize,
                _ => return Err(self.fail((param.start, "Not a numeric type."))),
            };
            *self.filament = id;
        }
        Ok(Operand::plain(Value::String(String::new()), start))
    }

    /// `expr::regex_replace` and `MyContext::regex_replace`
    /// (`PlaceholderParser.cpp:785-802,1882-1886,2489-2490`).
    fn regex_replace(&mut self) -> Result<Operand, String> {
        let subject = self.parse_or()?;
        if !self.take(Token::Comma) {
            return Err("expected comma in function".to_owned());
        }
        let pattern_offset = self.offsets.get(self.index).copied().unwrap_or(0);
        let Some(Token::PatternRegex(pattern)) = self.next() else {
            return Err(self.expect("regular_expression"));
        };
        if !self.take(Token::Comma) {
            return Err("expected comma in function".to_owned());
        }
        let replacement = self.parse_or()?;
        if !self.take(Token::Right) {
            return Err("expected closing parenthesis".to_owned());
        }
        if self.suppressed > 0 {
            return Ok(Operand::plain(Value::Bool(false), subject.start));
        }
        self.reject_deferred(&[&subject])?;
        let Value::String(text) = &subject.value else {
            return Err(self.fail((
                subject.start,
                "regex_replace() first parameter must be a string.",
            )));
        };
        let regex = regex::Regex::new(&pattern)
            .map_err(|_| self.fail((pattern_offset, "Regular expression compilation failed")))?;
        let replacement_text = to_string(&replacement.value);
        let result = regex
            .replace_all(text, |captures: &regex::Captures<'_>| {
                expand_regex_replacement(text, captures, &replacement_text)
            })
            .into_owned();
        let value = Value::String(result);
        let deferred = Deferred::of(&value);
        Ok(Operand {
            value,
            deferred,
            start: subject.start,
        })
    }

    fn empty(&mut self) -> Result<Value, String> {
        const PARAMETER: &str = "parameter of empty() is not a vector variable";
        let Some(Token::Ident(variable, offset)) = self.next() else {
            return Err(PARAMETER.to_owned());
        };
        let indexed = self.empty_index()?;
        if !self.take(Token::Right) {
            return Err(PARAMETER.to_owned());
        }
        if self.suppressed > 0 {
            return Ok(Value::Bool(false));
        }
        let Some(value) = self.lookup(&variable) else {
            self.unknown_offset = Some(offset);
            return Err(format!("unknown placeholder: {variable}"));
        };
        let Value::List(values) = value else {
            self.scalar_failure = Some((offset, PARAMETER));
            return Err(PARAMETER.to_owned());
        };
        if indexed {
            self.scalar_failure = Some((offset, PARAMETER));
            return Err(PARAMETER.to_owned());
        }
        Ok(Value::Bool(values.is_empty()))
    }

    fn empty_index(&mut self) -> Result<bool, String> {
        if !self.take(Token::LeftBracket) {
            return Ok(false);
        }
        let operand = self.parse_add()?;
        if self.suppressed == 0 && !matches!(operand.value.scalar(), Value::Integer(_)) {
            const MESSAGE: &str = "Non-integer index is not allowed to address a vector variable.";
            self.scalar_failure = Some((operand.start, MESSAGE));
            return Err(MESSAGE.to_owned());
        }
        if !self.take(Token::RightBracket) {
            return Err("expected closing index bracket".to_owned());
        }
        Ok(true)
    }

    /// `one_of_list` (`PlaceholderParser.cpp:2508-2519`): patterns are unary expressions
    /// or regex literals, with an optional comma after each pattern.
    fn one_of(&mut self) -> Result<bool, String> {
        let subject = self.parse_unary()?;
        if self.take(Token::Right) {
            return Ok(false);
        }
        if !self.take(Token::Comma) {
            return Err("expected closing parenthesis".to_owned());
        }
        let mut matched = false;
        while !matches!(self.peek(), Some(Token::Right) | None) {
            let (pattern, kind) = self.one_of_pattern()?;
            // A match suppresses subsequent match actions, not evaluation of their expressions.
            if !matched && self.suppressed == 0 {
                matched = self.matches_pattern(&subject, &pattern, kind)?;
            }
            self.take(Token::Comma);
        }
        if !self.take(Token::Right) {
            return Err("expected closing parenthesis".to_owned());
        }
        Ok(matched)
    }

    fn one_of_pattern(&mut self) -> Result<(Operand, PatternKind), String> {
        if let Some(Token::PatternRegex(pattern)) = self.peek() {
            let start = self.offsets[self.index] + 1;
            let pattern = Operand::plain(Value::String(pattern.clone()), start);
            self.index += 1;
            return Ok((pattern, PatternKind::LiteralRegex));
        }
        let kind = if self.take(Token::Tilde) {
            PatternKind::DynamicRegex
        } else {
            PatternKind::Exact
        };
        Ok((self.parse_unary()?, kind))
    }

    /// `one_of_test` and `one_of_test_regex` (`PlaceholderParser.cpp:804-842`).
    fn matches_pattern(
        &mut self,
        subject: &Operand,
        pattern: &Operand,
        kind: PatternKind,
    ) -> Result<bool, String> {
        if !matches!(kind, PatternKind::LiteralRegex) {
            self.reject_deferred(&[subject, pattern])?;
        }
        let Value::String(text) = &subject.value else {
            return Err(self.fail((
                subject.start,
                "one_of(): First parameter (the string to match against) has to be a string value",
            )));
        };
        if matches!(kind, PatternKind::LiteralRegex) {
            self.reject_deferred(&[subject])?;
        }
        let Value::String(pattern_text) = &pattern.value else {
            return Err(self.fail((subject.start, "one_of(): Pattern has to be a string value")));
        };
        match kind {
            PatternKind::Exact => Ok(text == pattern_text),
            PatternKind::DynamicRegex | PatternKind::LiteralRegex => {
                regex_is_match(pattern_text, text.as_bytes()).map_err(|_| {
                    self.fail((pattern.start, "Regular expression compilation failed"))
                })
            }
        }
    }

    /// The comma-separated arguments up to `)`, with the first token index of each.
    fn arguments(&mut self) -> Result<(Vec<Operand>, Vec<usize>), String> {
        let mut args = Vec::new();
        let mut starts = Vec::new();
        if self.take(Token::Right) {
            return Ok((args, starts));
        }
        loop {
            starts.push(self.index);
            args.push(self.parse_or()?);
            if self.take(Token::Right) {
                return Ok((args, starts));
            }
            if !self.take(Token::Comma) {
                return Err("expected comma in function".to_owned());
            }
        }
    }

    /// `interpolate_table` failures report at the x expression
    /// (`expr_x.it_range`, `PlaceholderParser.cpp:2007`) or at the earlier
    /// point's x (`it_range_x`, `:1982-1984`); `starts` holds each
    /// argument's first token index.
    fn interpolate_table(&mut self, args: &[Value], starts: &[usize]) -> Result<Value, String> {
        let (token, message) = match interpolate_table(args) {
            Ok(value) => return Ok(value),
            // Suppressed (inactive) branch: no evaluation failure.
            Err(_) if self.suppressed > 0 => return Ok(Value::Bool(false)),
            Err(InterpolateTableError::Invalid(message)) => return Err(message.to_owned()),
            Err(InterpolateTableError::OutsideRange) => {
                (starts[0], "Interpolation value is outside the table range")
            }
            Err(InterpolateTableError::NotIncreasing { point }) => (
                starts[point + 1] + 1,
                "X coordinates of the table must be increasing",
            ),
        };
        self.scalar_failure = Some((self.offsets[token], message));
        Err(message.to_owned())
    }
}

/// Boost `regex_replace` `format_default` expansion (`$$`, `$&`, `$0`, `` $` ``,
/// `$'`, `$n`/`$nn`, `${n}`) used by `PlaceholderParser.cpp:795`.
fn expand_regex_replacement(
    subject: &str,
    captures: &regex::Captures<'_>,
    replacement: &str,
) -> String {
    let mut out = String::with_capacity(replacement.len());
    let mut rest = replacement;
    while let Some(pos) = rest.find('$') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos + 1..];
        let Some(next) = rest.as_bytes().first().copied() else {
            out.push('$');
            break;
        };
        match next {
            b'$' => {
                out.push('$');
                rest = &rest[1..];
            }
            b'&' => {
                if let Some(m) = captures.get(0) {
                    out.push_str(m.as_str());
                }
                rest = &rest[1..];
            }
            b'`' => {
                if let Some(m) = captures.get(0) {
                    out.push_str(&subject[..m.start()]);
                }
                rest = &rest[1..];
            }
            b'\'' => {
                if let Some(m) = captures.get(0) {
                    out.push_str(&subject[m.end()..]);
                }
                rest = &rest[1..];
            }
            b'{' => rest = expand_braced_capture(rest, captures, &mut out),
            b'0'..=b'9' => {
                let two = rest
                    .get(..2)
                    .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|s| s.parse::<usize>().ok());
                let (idx, consumed) = match two {
                    Some(n) if n > 0 && n < captures.len() => (n, 2),
                    _ => (usize::from(next - b'0'), 1),
                };
                if let Some(m) = captures.get(idx) {
                    out.push_str(m.as_str());
                }
                rest = &rest[consumed..];
            }
            _ => out.push('$'),
        }
    }
    out.push_str(rest);
    out
}

fn expand_braced_capture<'a>(
    rest: &'a str,
    captures: &regex::Captures<'_>,
    out: &mut String,
) -> &'a str {
    let digits_len = rest[1..].bytes().take_while(u8::is_ascii_digit).count();
    if digits_len == 0 || rest.as_bytes().get(1 + digits_len) != Some(&b'}') {
        out.push('$');
        return rest;
    }
    if let Ok(idx) = rest[1..1 + digits_len].parse::<usize>()
        && let Some(m) = captures.get(idx)
    {
        out.push_str(m.as_str());
    }
    &rest[2 + digits_len..]
}
