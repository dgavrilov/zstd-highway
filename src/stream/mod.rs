//! Compression and decompression of [`std::io`] streams.
//!
//! ```
//! use std::io::{Read, Write};
//!
//! use zstd_highway::stream::{read, write};
//!
//! let mut encoder = write::Encoder::new(Vec::new(), 3);
//! encoder.write_all(b"Hello, ")?;
//! encoder.write_all(b"Zstandard!")?;
//! let frame = encoder.finish()?;
//!
//! let mut text = String::new();
//! read::Decoder::new(frame.as_slice()).read_to_string(&mut text)?;
//! assert_eq!(text, "Hello, Zstandard!");
//! # Ok::<(), std::io::Error>(())
//! ```

pub mod read;
pub mod write;

use std::io::{self, Read, Write};

/// Compresses all of `source` into one frame at `level`, and writes it to `destination`.
///
/// # Errors
///
/// The errors of `source`, of `destination`, and of the encoder.
pub fn copy_encode(mut source: impl Read, destination: impl Write, level: i32) -> io::Result<()> {
    let mut encoder = write::Encoder::new(destination, level);
    io::copy(&mut source, &mut encoder)?;
    encoder.finish()?;
    Ok(())
}

/// Decompresses all frames in `source`, and writes what they hold to `destination`.
///
/// # Errors
///
/// The errors of `source`, of `destination`, and of the decoder.
pub fn copy_decode(source: impl Read, mut destination: impl Write) -> io::Result<()> {
    io::copy(&mut read::Decoder::new(source), &mut destination)?;
    Ok(())
}
