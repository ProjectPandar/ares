use std::ffi::OsStr;

use ares_core::OptionValueKind;
use clap::{
    Arg, Command, Error,
    builder::{PossibleValue, StringValueParser, TypedValueParser},
};

#[derive(Clone, Debug)]
pub(super) enum ScalarOperand {
    Value { key: String, value: String },
    Cleared,
}

#[derive(Clone)]
pub(super) struct LegacyScalarParser<P> {
    key: &'static str,
    kind: OptionValueKind,
    inner: P,
}

impl<P> LegacyScalarParser<P> {
    pub(super) const fn new(key: &'static str, kind: OptionValueKind, inner: P) -> Self {
        Self { key, kind, inner }
    }
}

impl<P> TypedValueParser for LegacyScalarParser<P>
where
    P: TypedValueParser<Value = String>,
{
    type Value = ScalarOperand;

    fn parse_ref(
        &self,
        cmd: &Command,
        arg: Option<&Arg>,
        value: &OsStr,
    ) -> Result<Self::Value, Error> {
        let raw = StringValueParser::new().parse_ref(cmd, arg, value)?;
        let Some((key, operand)) =
            ares_core::normalize_cli_scalar_operand(self.kind, self.key, &raw)
        else {
            return Ok(ScalarOperand::Cleared);
        };
        let parsed = self.inner.parse_ref(cmd, arg, OsStr::new(&operand))?;
        Ok(ScalarOperand::Value { key, value: parsed })
    }

    fn possible_values(&self) -> Option<Box<dyn Iterator<Item = PossibleValue> + '_>> {
        self.inner.possible_values()
    }
}
