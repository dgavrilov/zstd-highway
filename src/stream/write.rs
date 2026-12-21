//! Compression into a [`Write`].

use std::io::{self, Write};

use crate::{CParameter, EndDirective, Output, Status};

/// As `ZSTD_CStreamOutSize()`: a block, and what a block header and a checksum add.
const BUFFER_LEN: usize = (128 << 10) + 3 + 4;

/// Compresses what is written to it, and writes the frame to `W`.
///
/// Call [`finish`](Self::finish) to end the frame: what is dropped without it is cut short.
#[derive(Debug)]
pub struct Encoder<W> {
    codec: crate::Encoder,
    writer: W,
    buffer: Box<[u8]>,
}

impl<W: Write> Encoder<W> {
    /// An encoder at `level` that writes to `writer`. 0 is [`DEFAULT_LEVEL`](crate::DEFAULT_LEVEL).
    pub fn new(writer: W, level: i32) -> Self {
        Self {
            codec: crate::Encoder::new(level),
            writer,
            buffer: vec![0; BUFFER_LEN].into_boxed_slice(),
        }
    }

    /// An encoder with a dictionary, raw or in zstd's format.
    ///
    /// # Errors
    ///
    /// [`ErrorKind::OutOfMemory`](io::ErrorKind::OutOfMemory) if the dictionary cannot be copied.
    pub fn with_dictionary(writer: W, level: i32, dictionary: &[u8]) -> io::Result<Self> {
        let mut encoder = Self::new(writer, level);
        encoder.codec.load_dictionary(dictionary)?;
        Ok(encoder)
    }

    /// See [`Encoder::set_parameter`](crate::Encoder::set_parameter). Before the first write.
    ///
    /// # Errors
    ///
    /// [`ErrorKind::InvalidInput`](io::ErrorKind::InvalidInput) for a value out of range, or once
    /// the frame has started.
    pub fn set_parameter(&mut self, parameter: CParameter) -> io::Result<()> {
        Ok(self.codec.set_parameter(parameter)?)
    }

    /// The size of all that is going to be written, for the frame header. Before the first write.
    ///
    /// # Errors
    ///
    /// [`ErrorKind::InvalidInput`](io::ErrorKind::InvalidInput) once the frame has started.
    pub fn set_pledged_src_size(&mut self, size: Option<u64>) -> io::Result<()> {
        Ok(self.codec.set_pledged_src_size(size)?)
    }

    /// The writer.
    pub fn get_ref(&self) -> &W {
        &self.writer
    }

    /// The writer. Writing to it directly corrupts the frame.
    pub fn get_mut(&mut self) -> &mut W {
        &mut self.writer
    }

    /// Ends the frame, flushes the writer, and returns it.
    ///
    /// # Errors
    ///
    /// The errors of the encoder and of the writer.
    pub fn finish(mut self) -> io::Result<W> {
        self.end_with(EndDirective::End)?;
        self.writer.flush()?;
        Ok(self.writer)
    }

    /// One step of the encoder, whose output goes to the writer.
    fn step(
        &mut self,
        input: &[u8],
        directive: EndDirective,
    ) -> io::Result<(usize, usize, Status)> {
        let mut out = Output::slice(&mut self.buffer);
        let (consumed, status) = self.codec.step(input, &mut out, directive)?;
        let written = out.written();
        drop(out);
        self.writer.write_all(&self.buffer[..written])?;
        Ok((consumed, written, status))
    }

    /// Steps without input until all is written.
    fn end_with(&mut self, directive: EndDirective) -> io::Result<()> {
        while self.step(&[], directive)?.2 == Status::Pending {}
        Ok(())
    }
}

impl<W: Write> Write for Encoder<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        loop {
            match self.step(data, EndDirective::Continue)? {
                (0, 0, _) => return Err(io::Error::other("the encoder made no progress")),
                // Output that waited took the room.
                (0, _, _) => {}
                (consumed, _, _) => return Ok(consumed),
            }
        }
    }

    /// Makes all that was written decodable, and flushes the writer.
    fn flush(&mut self) -> io::Result<()> {
        self.end_with(EndDirective::Flush)?;
        self.writer.flush()
    }
}
