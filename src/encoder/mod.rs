//! The zstd encoder. Derived from zstd 1.5.7 (LICENSE.md), whose parameters it takes.
#![forbid(unsafe_code)]
// Input, dictionaries and parameters come from anywhere and a panic aborts the process.
#![deny(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable
)]
#![warn(unused_must_use)]

mod block;
mod bytes;
mod channel;
mod dictionary;
mod entropy;
mod frame;
mod levels;
mod matches;
mod parameters;
mod post_split;
mod pre_split;
mod sequences;
mod stream;
mod sub_blocks;
mod vec;
mod window;
mod workers;

use crate::decoder::format::BLOCK_LEN_MAX;
use crate::decoder::{Output, Result};

pub use parameters::{DEFAULT_LEVEL, MIN_LEVEL};

/// The strongest level. Higher ones are taken as this one.
pub const MAX_LEVEL: i32 = levels::MAX_LEVEL;
pub use stream::{Encoder, EndDirective, Spare};

use frame::{FrameWriter, Start};
use parameters::{Purpose, Request};
use window::Input;

fn worst_case_len(len: usize) -> usize {
    let margin = BLOCK_LEN_MAX.saturating_sub(len) >> 11;
    len.saturating_add(len >> 8).saturating_add(margin)
}

/// The room that [`compress`] can need for `len` bytes, as `ZSTD_compressBound()` has it. `None`
/// if that is too many.
#[must_use]
pub fn compress_bound(len: usize) -> Option<usize> {
    const TOO_MANY: usize = 0xFF00_FF00_FF00_FF00;
    (len < TOO_MANY).then(|| worst_case_len(len))
}

/// Writes `bytes` as one frame at `level` to `out`, as `ZSTD_compress()` does.
///
/// # Errors
///
/// [`Error::DstSizeTooSmall`](crate::Error::DstSizeTooSmall) if `out` has less room than the frame
/// needs; [`compress_bound`] is always enough. An error takes back what it wrote.
#[inline(never)]
pub fn compress(bytes: &[u8], out: &mut Output<'_>, level: i32) -> Result<()> {
    let (request, len) = (Request::new(level), Some(bytes.len() as u64));
    let tuning = request.tuning(len, Purpose::Frame { dictionary_len: 0 });
    let plan = request.plan(tuning);
    let mut writer = FrameWriter::new(plan);
    writer.start(plan, len, Start::Frame(None))?;
    let written_before = out.written();
    let result = writer.write(&Input::alone(bytes, &[]), None, true, out);
    result.inspect_err(|_| out.rewind(written_before))?;
    Ok(())
}
