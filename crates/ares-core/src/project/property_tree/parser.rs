use super::entities::{is_attribute_name, is_node_name, is_text};
mod node;
use super::{Document, Node, ParseError, PtError};

pub(super) struct Parser<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) pos: usize,
}

impl Parser<'_> {
    pub(super) fn byte(&self, offset: usize) -> u8 {
        self.bytes.get(self.pos + offset).copied().unwrap_or(0)
    }

    pub(super) fn error(&self, message: &'static str) -> ParseError {
        ParseError {
            pos: self.pos,
            message,
        }
    }

    pub(super) fn skip_whitespace(&mut self) {
        while matches!(self.byte(0), b' ' | b'\t' | b'\n' | b'\r') {
            self.pos += 1;
        }
    }

    fn document(&mut self) -> Result<Document, ParseError> {
        if self.bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            self.pos = 3;
        }
        let mut children = Vec::new();
        let mut stack: Vec<Node> = Vec::new();
        while !self.document_next(&mut children, &mut stack)? {
            while !stack.is_empty() {
                self.content_next(&mut stack, &mut children)?;
            }
        }
        if !stack.is_empty() {
            return Err(self.error("unexpected end of data"));
        }
        Ok(Document { children })
    }

    fn document_next(
        &mut self,
        children: &mut Vec<Node>,
        stack: &mut Vec<Node>,
    ) -> Result<bool, ParseError> {
        self.skip_whitespace();
        if self.byte(0) == 0 {
            return Ok(true);
        }
        if self.byte(0) != b'<' {
            return Err(self.error("expected <"));
        }
        self.pos += 1;
        let parsed = self.parse_node()?;
        self.attach(parsed, stack, children);
        Ok(false)
    }

    fn attach(&self, parsed: ParsedNode, stack: &mut Vec<Node>, children: &mut Vec<Node>) {
        match parsed {
            ParsedNode::ElementStart { node, self_closing } => {
                if self_closing {
                    push_node(node, stack, children);
                } else {
                    stack.push(node);
                }
            }
            ParsedNode::Node(node) => push_node(node, stack, children),
            ParsedNode::None => {}
        }
    }

    fn content_next(
        &mut self,
        stack: &mut Vec<Node>,
        children: &mut Vec<Node>,
    ) -> Result<(), ParseError> {
        let contents_start = self.pos;
        match self.byte(0) {
            b'<' => self.content_markup(stack, children),
            0 => Err(self.error("unexpected end of data")),
            _ => {
                let value = self.parse_text(contents_start)?;
                stack
                    .last_mut()
                    .expect("element stack non-empty")
                    .value
                    .extend_from_slice(&value);
                Ok(())
            }
        }
    }

    fn content_markup(
        &mut self,
        stack: &mut Vec<Node>,
        children: &mut Vec<Node>,
    ) -> Result<(), ParseError> {
        if self.byte(1) == b'/' {
            return self.close_element(stack, children);
        }
        self.pos += 1;
        let parsed = self.parse_node()?;
        self.attach(parsed, stack, children);
        Ok(())
    }

    fn close_element(
        &mut self,
        stack: &mut Vec<Node>,
        children: &mut Vec<Node>,
    ) -> Result<(), ParseError> {
        self.pos += 2;
        self.skip_name();
        self.skip_whitespace();
        if self.byte(0) != b'>' {
            return Err(self.error("expected >"));
        }
        self.pos += 1;
        let node = stack.pop().expect("element stack non-empty");
        push_node(node, stack, children);
        Ok(())
    }

    pub(super) fn skip_name(&mut self) {
        while is_node_name(self.byte(0)) {
            self.pos += 1;
        }
    }

    fn parse_element(&mut self) -> Result<ParsedNode, ParseError> {
        let start = self.pos;
        while is_node_name(self.byte(0)) {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(ParseError {
                pos: start,
                message: "expected element name",
            });
        }
        let name = self.bytes[start..self.pos].to_vec();
        self.skip_whitespace();
        let mut attributes = Vec::new();
        while is_attribute_name(self.byte(0)) {
            let attr_start = self.pos;
            self.pos += 1;
            while is_attribute_name(self.byte(0)) {
                self.pos += 1;
            }
            if self.pos == attr_start {
                return Err(ParseError {
                    pos: attr_start,
                    message: "expected attribute name",
                });
            }
            let attr_name = self.bytes[attr_start..self.pos].to_vec();
            self.skip_whitespace();
            if self.byte(0) != b'=' {
                return Err(self.error("expected ="));
            }
            self.pos += 1;
            self.skip_whitespace();
            let quote = self.byte(0);
            if quote != b'\'' && quote != b'"' {
                return Err(self.error("expected ' or \""));
            }
            self.pos += 1;
            let value = self.parse_value(quote)?;
            if self.byte(0) != quote {
                return Err(self.error("expected ' or \""));
            }
            self.pos += 1;
            attributes.push((attr_name, value));
            self.skip_whitespace();
        }
        let self_closing = match self.byte(0) {
            b'>' => {
                self.pos += 1;
                false
            }
            b'/' => {
                self.pos += 1;
                if self.byte(0) != b'>' {
                    return Err(self.error("expected >"));
                }
                self.pos += 1;
                true
            }
            _ => return Err(self.error("expected >")),
        };
        Ok(ParsedNode::ElementStart {
            node: Node {
                name,
                value: Vec::new(),
                attributes,
                children: Vec::new(),
            },
            self_closing,
        })
    }

    pub(super) fn parse_text(&mut self, contents_start: usize) -> Result<Vec<u8>, ParseError> {
        let mut out = Vec::new();
        if self.pos < contents_start {
            self.pos = contents_start;
        }
        while is_text(self.byte(0)) {
            if self.byte(0) == b'&' {
                super::entities::expand_reference(self.bytes, &mut self.pos, &mut out).map_err(
                    |message| ParseError {
                        pos: self.pos,
                        message,
                    },
                )?;
            } else {
                out.push(self.byte(0));
                self.pos += 1;
            }
        }
        Ok(out)
    }

    pub(super) fn parse_value(&mut self, quote: u8) -> Result<Vec<u8>, ParseError> {
        let mut out = Vec::new();
        loop {
            let byte = self.byte(0);
            if byte == quote || byte == 0 {
                return Ok(out);
            }
            if byte == b'&' {
                super::entities::expand_reference(self.bytes, &mut self.pos, &mut out).map_err(
                    |message| ParseError {
                        pos: self.pos,
                        message,
                    },
                )?;
            } else {
                out.push(byte);
                self.pos += 1;
            }
        }
    }
}

fn push_node(node: Node, stack: &mut [Node], children: &mut Vec<Node>) {
    if node.name.is_empty() {
        if let Some(parent) = stack.last_mut() {
            parent.value.extend_from_slice(&node.value);
        }
        return;
    }
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else {
        children.push(node);
    }
}

pub(super) enum ParsedNode {
    ElementStart { node: Node, self_closing: bool },
    Node(Node),
    None,
}

pub(super) fn parse(input: &[u8]) -> Result<Document, PtError> {
    let end = input
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(input.len());
    let bytes = &input[..end];
    let mut parser = Parser { bytes, pos: 0 };
    parser.document().map_err(|error| PtError::Xml {
        line: super::line_at(bytes, error.pos),
        message: error.message.to_owned(),
    })
}
