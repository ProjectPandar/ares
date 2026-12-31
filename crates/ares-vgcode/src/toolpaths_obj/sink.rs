//! Bounded output buffer for the streaming toolpath exporter.

use super::EXPORT_CHUNK_SIZE;

pub(super) struct ChunkSink<'a, E> {
    buffer: Vec<u8>,
    sink: &'a mut (dyn FnMut(&[u8]) -> Result<(), E> + 'a),
}

impl<'a, E> ChunkSink<'a, E> {
    pub(super) fn new(sink: &'a mut (dyn FnMut(&[u8]) -> Result<(), E> + 'a)) -> Self {
        Self {
            buffer: Vec::with_capacity(EXPORT_CHUNK_SIZE + 4096),
            sink,
        }
    }

    pub(super) fn bytes(&mut self) -> &mut Vec<u8> {
        &mut self.buffer
    }

    pub(super) fn flush_if_full(&mut self) -> Result<(), E> {
        if self.buffer.len() >= EXPORT_CHUNK_SIZE {
            self.flush()?;
        }
        Ok(())
    }

    pub(super) fn finish(&mut self) -> Result<(), E> {
        self.flush()
    }

    fn flush(&mut self) -> Result<(), E> {
        if !self.buffer.is_empty() {
            (self.sink)(&self.buffer)?;
            self.buffer.clear();
        }
        Ok(())
    }
}
