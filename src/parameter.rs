//! Typed parameters of [`Encoder`](crate::Encoder) and [`Decoder`](crate::Decoder).
//!
//! The names follow `ZSTD_cParameter` and `ZSTD_dParameter`, as the `zstd` crate does. A value of
//! 0 asks for the default where zstd allows it.

use crate::decoder::{Error, Result};

/// How hard the encoder searches for matches, from the quickest on. The values are `ZSTD_strategy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Strategy {
    /// One hash table, and the match it holds.
    Fast = 1,
    /// Hash tables for short and for long matches.
    DoubleFast = 2,
    /// The first match along a chain of earlier positions.
    Greedy = 3,
    /// Also looks for a better match one position later.
    Lazy = 4,
    /// Also two positions later.
    Lazy2 = 5,
    /// [`Lazy2`](Self::Lazy2) with a binary tree of earlier positions.
    BinaryTreeLazy2 = 6,
    /// Chooses the cheapest series of matches and literals.
    BinaryTreeOptimal = 7,
    /// Searches more for it.
    BinaryTreeUltra = 8,
    /// Also takes two passes over the first block.
    BinaryTreeUltra2 = 9,
}

/// Whether frames start with the magic number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum FrameFormat {
    /// RFC 8878 frames.
    #[default]
    One,
    /// Without the 4 bytes of the magic number.
    Magicless,
}

/// A compression parameter for [`Encoder::set_parameter`](crate::Encoder::set_parameter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CParameter {
    /// Up to 22, or negative for faster levels. 0 is [`DEFAULT_LEVEL`](crate::DEFAULT_LEVEL).
    CompressionLevel(i32),
    /// The log of the largest distance to a match, 10 to 31.
    WindowLog(u32),
    /// The log of the entries in the hash table of the match finder.
    HashLog(u32),
    /// The log of the entries in its chain or tree of earlier positions.
    ChainLog(u32),
    /// The log of how many earlier positions it tries.
    SearchLog(u32),
    /// The shortest match it looks for, 3 to 7.
    MinMatch(u32),
    /// For the optimal strategies, from which length a match is taken right away; for
    /// [`Strategy::Fast`], how quickly it skips ahead without matches.
    TargetLength(u32),
    /// How hard the match finder works.
    Strategy(Strategy),
    /// Blocks are cut to about this many compressed bytes, at least 1340.
    TargetCBlockSize(u32),
    /// Finds matches as far back as the window reaches; it widens the default window to 2^27.
    EnableLongDistanceMatching(bool),
    /// The log of the entries in the table of long-distance matching.
    LdmHashLog(u32),
    /// The shortest long-distance match, 4 to 4096.
    LdmMinMatch(u32),
    /// The log of the entries in each bucket of that table, 1 to 8.
    LdmBucketSizeLog(u32),
    /// The log of how many positions go by for one to enter the table.
    LdmHashRateLog(u32),
    /// Writes the size of the content into the frame header when it is known. On by default.
    ContentSizeFlag(bool),
    /// Ends each frame with a checksum of its content.
    ChecksumFlag(bool),
    /// Writes the ID of the dictionary into the frame header. On by default.
    DictIdFlag(bool),
    /// Threads that compress jobs in parallel, up to 256. 0 compresses on the calling thread.
    NbWorkers(u32),
    /// The input of each job, from 512 KiB on. 0 lets the encoder choose.
    JobSize(u32),
    /// How much of the previous job each job reloads, 0 to 9.
    OverlapSizeLog(u32),
    /// Whether frames start with the magic number.
    Format(FrameFormat),
}

/// A decompression parameter for [`Decoder::set_parameter`](crate::Decoder::set_parameter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DParameter {
    /// Frames whose window is larger are refused. 0 means 2^27, the default.
    WindowLogMax(u32),
}

fn signed(value: u32) -> Result<i32> {
    i32::try_from(value).map_err(|_| Error::ParameterOutOfBound)
}

impl CParameter {
    /// The `ZSTD_cParameter` and its value.
    pub(crate) fn key_value(self) -> Result<(u32, i32)> {
        Ok(match self {
            Self::Format(format) => (10, (format == FrameFormat::Magicless).into()),
            Self::CompressionLevel(level) => (100, level),
            Self::WindowLog(log) => (101, signed(log)?),
            Self::HashLog(log) => (102, signed(log)?),
            Self::ChainLog(log) => (103, signed(log)?),
            Self::SearchLog(log) => (104, signed(log)?),
            Self::MinMatch(len) => (105, signed(len)?),
            Self::TargetLength(len) => (106, signed(len)?),
            Self::Strategy(strategy) => (107, strategy as i32),
            Self::TargetCBlockSize(size) => (130, signed(size)?),
            // 0 leaves it to the encoder, 1 enables and 2 disables.
            Self::EnableLongDistanceMatching(enable) => (160, if enable { 1 } else { 2 }),
            Self::LdmHashLog(log) => (161, signed(log)?),
            Self::LdmMinMatch(len) => (162, signed(len)?),
            Self::LdmBucketSizeLog(log) => (163, signed(log)?),
            Self::LdmHashRateLog(log) => (164, signed(log)?),
            Self::ContentSizeFlag(on) => (200, on.into()),
            Self::ChecksumFlag(on) => (201, on.into()),
            Self::DictIdFlag(on) => (202, on.into()),
            Self::NbWorkers(count) => (400, signed(count)?),
            Self::JobSize(size) => (401, signed(size)?),
            Self::OverlapSizeLog(log) => (402, signed(log)?),
        })
    }
}

impl DParameter {
    /// The `ZSTD_dParameter` and its value.
    pub(crate) fn key_value(self) -> Result<(u32, i32)> {
        Ok(match self {
            Self::WindowLogMax(log) => (100, signed(log)?),
        })
    }
}
