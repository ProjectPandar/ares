use std::ffi::OsStr;

use ares_core::OptionValueKind;
use clap::{
    Arg, Command, Error,
    builder::{PossibleValue, StringValueParser, TypedValueParser},
};

#[derive(Clone, Debug)]
pub(super) struct ScalarOperand {
    pub(super) key: String,
    pub(super) value: String,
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
        let (key, operand) =
            match ares_core::normalize_cli_scalar_operand(self.kind, self.key, &raw) {
                Some(normalized) => normalized,
                None => (self.key.to_owned(), raw),
            };
        let parsed = self.inner.parse_ref(cmd, arg, OsStr::new(&operand))?;
        Ok(ScalarOperand { key, value: parsed })
    }

    fn possible_values(&self) -> Option<Box<dyn Iterator<Item = PossibleValue> + '_>> {
        self.inner.possible_values()
    }
}
