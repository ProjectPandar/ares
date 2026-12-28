//! Boost.PropertyTree `read_xml` rapidxml parser (`boost/property_tree/detail/
//! rapidxml.hpp`, `xml_parser_read_rapidxml.hpp`, Boost 1.84).

use std::fmt;

mod entities;
mod parser;

#[derive(Clone, Debug, Default)]
pub(crate) struct Node {
    pub(crate) name: Vec<u8>,
    pub(crate) value: Vec<u8>,
    pub(crate) attributes: Vec<(Vec<u8>, Vec<u8>)>,
    pub(crate) children: Vec<Node>,
}

impl Node {
    pub(crate) fn name(&self) -> &[u8] {
        &self.name
    }

    pub(crate) fn children_named<'a>(
        &'a self,
        name: &'a [u8],
    ) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |child| child.name == name)
    }

    pub(crate) fn attribute(&self, name: &[u8]) -> Result<&[u8], PtError> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_slice())
            .ok_or_else(|| {
                PtError::NoSuchNode(format!("<xmlattr>.{}", String::from_utf8_lossy(name)))
            })
    }

    pub(crate) fn attribute_optional(&self, name: &[u8]) -> Option<&[u8]> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_slice())
    }

    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.value).into_owned()
    }

    pub(crate) fn attribute_text(&self, name: &[u8]) -> Result<String, PtError> {
        self.attribute(name)
            .map(|value| String::from_utf8_lossy(value).into_owned())
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Document {
    pub(crate) children: Vec<Node>,
}

impl Document {
    pub(crate) fn child(&self, name: &[u8]) -> Result<&Node, PtError> {
        self.children
            .iter()
            .find(|child| child.name == name)
            .ok_or_else(|| PtError::NoSuchNode(String::from_utf8_lossy(name).into_owned()))
    }

    pub(crate) fn first(&self) -> Option<&Node> {
        self.children.first()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PtError {
    Xml { line: usize, message: String },
    NoSuchNode(String),
}

impl fmt::Display for PtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml { line, message } => write!(f, "<unspecified file>({line}): {message}"),
            Self::NoSuchNode(name) => write!(f, "No such node ({name})"),
        }
    }
}

struct ParseError {
    pos: usize,
    message: &'static str,
}

pub(crate) fn parse(input: &[u8]) -> Result<Document, PtError> {
    parser::parse(input)
}

pub(super) fn line_at(bytes: &[u8], pos: usize) -> usize {
    bytes[..pos.min(bytes.len())]
        .iter()
        .filter(|&&byte| byte == b'\n')
        .count()
        + 1
}
