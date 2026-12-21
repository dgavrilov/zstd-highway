//! Decompression from a [`Read`].

use std::io::{self, BufRead, BufReader, Read};

use crate::{DParameter, Output, Status};

/// As `ZSTD_DStreamInSize()`: a block and its header.
const BUFFER_LEN: usize = (128 << 10) + 3;

/// Reads the content of the frames in `R`, one after the other.
#[derive(Debug)]
pub struct Decoder<R> {
    codec: crate::Decoder,
    reader: R,
    /// Within a frame that has to end before the input does.
    is_in_frame: bool,
}

impl<R: Read> Decoder<BufReader<R>> {
    /// A decoder that buffers what it reads from `reader`.
    pub fn new(reader: R) -> Self {
        Decoder::with_buffer(BufReader::with_capacity(BUFFER_LEN, reader))
    }

    /// A decoder with a dictionary, raw or in zstd's format.
    ///
    /// # Errors
    ///
    /// [`ErrorKind::InvalidData`](io::ErrorKind::InvalidData) for a corrupted dictionary.
    pub fn with_dictionary(reader: R, dictionary: &[u8]) -> io::Result<Self> {
        let mut decoder = Self::new(reader);
        decoder.codec.load_dictionary(dictionary)?;
        Ok(decoder)
    }
}

impl<R: BufRead> Decoder<R> {
    /// A decoder that reads from the buffer of `reader`.
    pub fn with_buffer(reader: R) -> Self {
        Self {
            codec: crate::Decoder::new(),
            reader,
            is_in_frame: false,
        }
    }

    /// See [`Decoder::set_parameter`](crate::Decoder::set_parameter). Before the first read.
    ///
    /// # Errors
    ///
    /// [`ErrorKind::InvalidInput`](io::ErrorKind::InvalidInput) for a value out of range, or
    /// within a frame.
    pub fn set_parameter(&mut self, parameter: DParameter) -> io::Result<()> {
        Ok(self.codec.set_parameter(parameter)?)
    }

    /// The reader.
    pub fn get_ref(&self) -> &R {
        &self.reader
    }

    /// The reader. Reading from it directly corrupts the stream.
    pub fn get_mut(&mut self) -> &mut R {
        &mut self.reader
    }

    /// The reader, with what is left in its buffer.
    pub fn into_inner(self) -> R {
        self.reader
    }
}

impl<R: BufRead> Read for Decoder<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            let input = self.reader.fill_buf()?;
            let is_at_end = input.is_empty();
            let mut out = Output::slice(buf);
            let (consumed, status) = self.codec.step(input, &mut out)?;
            let written = out.written();
            self.reader.consume(consumed);
            if status == Status::Complete {
                self.is_in_frame = false;
            } else if consumed != 0 || written != 0 {
                self.is_in_frame = true;
            }
            match (written, is_at_end) {
                (0, true) if self.is_in_frame => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "the zstd frame is cut short",
                    ));
                }
                (0, false) if consumed == 0 => {
                    return Err(io::Error::other("the decoder made no progress"));
                }
                (0, false) => {}
                (written, _) => return Ok(written),
            }
        }
    }
}
