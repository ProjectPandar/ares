use super::super::{Node, entities::is_whitespace};
use super::{ParseError, ParsedNode, Parser};

impl Parser<'_> {
    pub(super) fn parse_node(&mut self) -> Result<ParsedNode, ParseError> {
        match self.byte(0) {
            b'?' => {
                self.pos += 1;
                if matches!(self.byte(0), b'x' | b'X')
                    && matches!(self.byte(1), b'm' | b'M')
                    && matches!(self.byte(2), b'l' | b'L')
                    && is_whitespace(self.byte(3))
                {
                    self.pos += 4;
                    self.parse_xml_declaration()?;
                    Ok(ParsedNode::None)
                } else {
                    self.parse_pi()?;
                    Ok(ParsedNode::None)
                }
            }
            b'!' => self.parse_bang(),
            _ => self.parse_element(),
        }
    }

    fn parse_bang(&mut self) -> Result<ParsedNode, ParseError> {
        if self.byte(1) == b'-' && self.byte(2) == b'-' {
            self.pos += 3;
            let value = self.parse_comment()?;
            return Ok(ParsedNode::Node(Node {
                name: b"<xmlcomment>".to_vec(),
                value,
                attributes: Vec::new(),
                children: Vec::new(),
            }));
        }
        if self.byte(1) == b'[' && self.bytes.get(self.pos + 2..self.pos + 8) == Some(b"CDATA[") {
            self.pos += 8;
            let value = self.parse_cdata()?;
            return Ok(ParsedNode::Node(Node {
                name: Vec::new(),
                value,
                attributes: Vec::new(),
                children: Vec::new(),
            }));
        }
        if self.byte(1) == b'D'
            && self.bytes.get(self.pos + 2..self.pos + 8) == Some(b"OCTYPE")
            && is_whitespace(self.byte(8))
        {
            self.pos += 9;
            self.parse_doctype()?;
            return Ok(ParsedNode::None);
        }
        self.pos += 1;
        while self.byte(0) != b'>' {
            if self.byte(0) == 0 {
                return Err(self.error("unexpected end of data"));
            }
            self.pos += 1;
        }
        self.pos += 1;
        Ok(ParsedNode::None)
    }

    pub(super) fn parse_xml_declaration(&mut self) -> Result<(), ParseError> {
        loop {
            if self.byte(0) == b'?' && self.byte(1) == b'>' {
                self.pos += 2;
                return Ok(());
            }
            if self.byte(0) == 0 {
                return Err(self.error("unexpected end of data"));
            }
            self.pos += 1;
        }
    }

    pub(super) fn parse_pi(&mut self) -> Result<(), ParseError> {
        loop {
            if self.byte(0) == b'?' && self.byte(1) == b'>' {
                self.pos += 2;
                return Ok(());
            }
            if self.byte(0) == 0 {
                return Err(self.error("unexpected end of data"));
            }
            self.pos += 1;
        }
    }

    pub(super) fn parse_comment(&mut self) -> Result<Vec<u8>, ParseError> {
        let start = self.pos;
        loop {
            if self.byte(0) == b'-' && self.byte(1) == b'-' && self.byte(2) == b'>' {
                let value = self.bytes[start..self.pos].to_vec();
                self.pos += 3;
                return Ok(value);
            }
            if self.byte(0) == 0 {
                return Err(self.error("unexpected end of data"));
            }
            self.pos += 1;
        }
    }

    pub(super) fn parse_cdata(&mut self) -> Result<Vec<u8>, ParseError> {
        let start = self.pos;
        loop {
            if self.byte(0) == b']' && self.byte(1) == b']' && self.byte(2) == b'>' {
                let value = self.bytes[start..self.pos].to_vec();
                self.pos += 3;
                return Ok(value);
            }
            if self.byte(0) == 0 {
                return Err(self.error("unexpected end of data"));
            }
            self.pos += 1;
        }
    }

    fn skip_bracket_section(&mut self) -> Result<(), ParseError> {
        let mut depth = 1usize;
        while depth > 0 {
            match self.byte(0) {
                b'[' => depth += 1,
                b']' => depth -= 1,
                0 => return Err(self.error("unexpected end of data")),
                _ => {}
            }
            self.pos += 1;
        }
        Ok(())
    }

    pub(super) fn parse_doctype(&mut self) -> Result<(), ParseError> {
        loop {
            match self.byte(0) {
                b'>' => {
                    self.pos += 1;
                    return Ok(());
                }
                b'[' => {
                    self.pos += 1;
                    self.skip_bracket_section()?;
                }
                0 => return Err(self.error("unexpected end of data")),
                _ => self.pos += 1,
            }
        }
    }
}
