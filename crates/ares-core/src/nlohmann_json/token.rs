#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Token {
    Uninitialized,
    LiteralTrue,
    LiteralFalse,
    LiteralNull,
    ValueString,
    ValueUnsigned,
    ValueInteger,
    ValueFloat,
    BeginArray,
    BeginObject,
    EndArray,
    EndObject,
    NameSeparator,
    ValueSeparator,
    ParseError,
    EndOfInput,
    LiteralOrValue,
}

impl Token {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Uninitialized => "<uninitialized>",
            Self::LiteralTrue => "true literal",
            Self::LiteralFalse => "false literal",
            Self::LiteralNull => "null literal",
            Self::ValueString => "string literal",
            Self::ValueUnsigned | Self::ValueInteger | Self::ValueFloat => "number literal",
            Self::BeginArray => "'['",
            Self::BeginObject => "'{'",
            Self::EndArray => "']'",
            Self::EndObject => "'}'",
            Self::NameSeparator => "':'",
            Self::ValueSeparator => "','",
            Self::ParseError => "<parse error>",
            Self::EndOfInput => "end of input",
            Self::LiteralOrValue => "'[', '{', or a literal",
        }
    }
}
