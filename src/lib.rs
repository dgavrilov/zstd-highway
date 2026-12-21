//! A Zstandard ([RFC 8878]) encoder and decoder in Rust, with SIMD kernels from Google
//! [Highway]. It is the codec of [Bun] 1.5.0, made to build on stable Rust.
//!
//! - [`compress_to_vec`] and [`decompress_to_vec`] work on whole buffers.
//! - [`stream::write::Encoder`] and [`stream::read::Decoder`] adapt [`std::io`] streams.
//! - [`Encoder`] and [`Decoder`] are the streaming contexts underneath, as `ZSTD_CCtx` and
//!   `ZSTD_DCtx` are, with [`CParameter`] and [`DParameter`] for what zstd lets one tune.
//!
//! ```
//! let data = b"Hello, Zstandard! ".repeat(100);
//! let frame = zstd_highway::compress_to_vec(&data, 3)?;
//! assert!(frame.len() < data.len());
//! assert_eq!(zstd_highway::decompress_to_vec(&frame)?, data);
//! # Ok::<(), zstd_highway::Error>(())
//! ```
//!
//! Allocations that fail are [`Error::MemoryAllocation`], not an abort.
//!
//! [RFC 8878]: https://www.rfc-editor.org/rfc/rfc8878
//! [Highway]: https://github.com/google/highway
//! [Bun]: https://bun.com

// Not public API: the codec's layers, for the integration tests. Their types need no `Debug`.
#[doc(hidden)]
#[allow(missing_debug_implementations)]
pub mod decoder;
#[doc(hidden)]
#[allow(missing_debug_implementations)]
pub mod encoder;
#[doc(hidden)]
#[allow(missing_debug_implementations)]
pub mod highway;
mod parameter;
mod shared;
pub mod stream;

use core::mem::MaybeUninit;

pub use decoder::{
    ContentSize, Decoder, Dictionary, Error, FrameLen, Output, Result, SpareTables, Status,
    decompress, decompress_with, decompressed_size, frame_content_size, frame_len, may_start_frame,
};
pub use encoder::{
    DEFAULT_LEVEL, Encoder, EndDirective, MAX_LEVEL, MIN_LEVEL, Spare, compress, compress_bound,
};
pub use parameter::{CParameter, DParameter, FrameFormat, Strategy};

/// The examples of the README are tested too.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

/// `Debug` for types whose state is no one's business.
macro_rules! opaque_debug {
    ($($name:ident $(<$lifetime:lifetime>)?),* $(,)?) => {$(
        impl core::fmt::Debug for $name$(<$lifetime>)? {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }
    )*};
}

opaque_debug!(
    Encoder,
    Decoder,
    Spare,
    SpareTables,
    Output<'_>,
    Dictionary<'_>
);

/// A size in a frame header gets no more memory than this before anything is decoded.
const PREALLOCATED_MAX: u64 = 16 << 20;

/// Compresses `src` into one frame at `level`.
///
/// # Errors
///
/// [`Error::MemoryAllocation`], or [`Error::SrcSizeWrong`] if `src` is too large for a frame.
pub fn compress_to_vec(src: &[u8], level: i32) -> Result<Vec<u8>> {
    let bound = compress_bound(src.len()).ok_or(Error::SrcSizeWrong)?;
    let mut out = Vec::new();
    out.try_reserve_exact(bound)?;
    compress(src, &mut Output::spare_capacity(&mut out, bound), level)?;
    Ok(out)
}

/// Decompresses all frames in `src`, and skips skippable ones.
///
/// # Errors
///
/// What [`Decoder::step`] finds, or [`Error::SrcSizeWrong`] if the last frame is cut short.
pub fn decompress_to_vec(src: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    if let ContentSize::Known(size) = decompressed_size(src) {
        // A size in the header is a claim of the input, so only so much is taken at its word.
        out.try_reserve_exact(size.min(PREALLOCATED_MAX) as usize)?;
        if size <= PREALLOCATED_MAX {
            decompress(
                src,
                &mut Output::spare_capacity(&mut out, size as usize),
                None,
            )?;
            return Ok(out);
        }
    }
    let mut decoder = Decoder::new();
    let mut input = src;
    while !input.is_empty() {
        let len_before = out.len();
        let (consumed, status) = decoder.step_to_vec(input, &mut out, usize::MAX)?;
        input = input.get(consumed..).unwrap_or_default();
        let is_stuck = consumed == 0 && out.len() == len_before;
        if status == Status::Pending && (input.is_empty() || is_stuck) {
            return Err(Error::SrcSizeWrong);
        }
    }
    Ok(out)
}

/// Heap storage for one `T`, or `None` when the allocator refuses. Stable Rust has no
/// `Box::try_new_uninit`.
pub(crate) fn try_new_uninit<T>() -> Option<Box<MaybeUninit<T>>> {
    let layout = std::alloc::Layout::new::<T>();
    if layout.size() == 0 {
        return Some(Box::new(MaybeUninit::uninit()));
    }
    // SAFETY: the layout is not zero-sized.
    let pointer = unsafe { std::alloc::alloc(layout) }.cast::<MaybeUninit<T>>();
    // SAFETY: the global allocator gave it with the layout that `Box` frees it with.
    (!pointer.is_null()).then(|| unsafe { Box::from_raw(pointer) })
}
