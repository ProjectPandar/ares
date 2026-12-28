use std::borrow::Cow;
use std::ops::Range;

pub(super) struct Output<'a> {
    source: &'a [u8],
    copied: usize,
    processed: usize,
    buffer: Option<Vec<u8>>,
}

impl<'a> Output<'a> {
    pub(super) fn new(source: &'a [u8]) -> Self {
        Self {
            source,
            copied: 0,
            processed: 0,
            buffer: None,
        }
    }

    pub(super) fn emit(&mut self, range: Range<usize>, generated: &[u8]) {
        let end = range.end;
        self.processed = end;
        let unchanged = generated == &self.source[range.clone()];
        if let Some(buffer) = &mut self.buffer {
            if unchanged {
                buffer.extend_from_slice(&self.source[range]);
            } else {
                buffer.extend_from_slice(generated);
            }
            self.copied = end;
        } else if !unchanged {
            let mut buffer = Vec::with_capacity(self.source.len());
            buffer.extend_from_slice(&self.source[..range.start]);
            buffer.extend_from_slice(generated);
            self.buffer = Some(buffer);
            self.copied = end;
        }
    }

    pub(super) fn drop_range(&mut self, range: Range<usize>) {
        self.emit(range, &[]);
    }

    pub(super) fn finish(self) -> Cow<'a, [u8]> {
        match self.buffer {
            Some(mut buffer) => {
                buffer.extend_from_slice(&self.source[self.copied..]);
                Cow::Owned(buffer)
            }
            None => Cow::Borrowed(self.source),
        }
    }

    pub(super) fn finish_tolerant(self) -> Vec<u8> {
        match self.buffer {
            Some(buffer) => buffer,
            None => self.source[..self.processed].to_vec(),
        }
    }
}
