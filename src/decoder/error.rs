//! What can go wrong, in the encoder too.

macro_rules! errors {
    ($($(#[$doc:meta])* $variant:ident = $code:literal, $name:literal, $message:literal;)*) => {
        /// What went wrong. The values are those of `ZSTD_ErrorCode`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        #[repr(u8)]
        pub enum Error {
            $(#[doc = $message] #[doc = ""] $(#[$doc])* $variant = $code,)*
        }

        impl Error {
            /// The name of the `ZSTD_ErrorCode`, such as `ZSTD_error_corruption_detected`.
            #[must_use]
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }

            /// What zstd's `ZSTD_getErrorString()` says.
            #[must_use]
            pub fn message(self) -> &'static str {
                match self {
                    $(Self::$variant => $message,)*
                }
            }
        }
    };
}

errors! {
    /// For what the types allow and the code rules out.
    Internal = 1, "ZSTD_error_GENERIC", "Error (generic)";
    PrefixUnknown = 10, "ZSTD_error_prefix_unknown", "Unknown frame descriptor";
    FrameParameterUnsupported = 14, "ZSTD_error_frameParameter_unsupported", "Unsupported frame parameter";
    WindowTooLarge = 16, "ZSTD_error_frameParameter_windowTooLarge", "Frame requires too much memory for decoding";
    CorruptionDetected = 20, "ZSTD_error_corruption_detected", "Data corruption detected";
    ChecksumWrong = 22, "ZSTD_error_checksum_wrong", "Restored data doesn't match checksum";
    LiteralsHeaderWrong = 24, "ZSTD_error_literals_headerWrong", "Header of Literals' block doesn't respect format specification";
    DictionaryCorrupted = 30, "ZSTD_error_dictionary_corrupted", "Dictionary is corrupted";
    DictionaryWrong = 32, "ZSTD_error_dictionary_wrong", "Dictionary mismatch";
    ParameterUnsupported = 40, "ZSTD_error_parameter_unsupported", "Unsupported parameter";
    ParameterOutOfBound = 42, "ZSTD_error_parameter_outOfBound", "Parameter is out of bound";
    StageWrong = 60, "ZSTD_error_stage_wrong", "Operation not authorized at current processing stage";
    MemoryAllocation = 64, "ZSTD_error_memory_allocation", "Allocation error : not enough memory";
    DstSizeTooSmall = 70, "ZSTD_error_dstSize_tooSmall", "Destination buffer is too small";
    SrcSizeWrong = 72, "ZSTD_error_srcSize_wrong", "Src size is incorrect";
    NoForwardProgressDestFull = 80, "ZSTD_error_noForwardProgress_destFull", "Operation made no progress over multiple calls, due to output buffer being full";
    NoForwardProgressInputEmpty = 82, "ZSTD_error_noForwardProgress_inputEmpty", "Operation made no progress over multiple calls, due to input being empty";
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for Error {}

impl From<Error> for std::io::Error {
    fn from(error: Error) -> Self {
        use std::io::ErrorKind;
        let kind = match error {
            Error::MemoryAllocation => ErrorKind::OutOfMemory,
            Error::ParameterUnsupported
            | Error::ParameterOutOfBound
            | Error::StageWrong
            | Error::SrcSizeWrong => ErrorKind::InvalidInput,
            Error::DstSizeTooSmall
            | Error::NoForwardProgressDestFull
            | Error::NoForwardProgressInputEmpty
            | Error::Internal => ErrorKind::Other,
            _ => ErrorKind::InvalidData,
        };
        Self::new(kind, error)
    }
}

impl From<std::collections::TryReserveError> for Error {
    fn from(_: std::collections::TryReserveError) -> Self {
        Self::MemoryAllocation
    }
}

/// The result of this crate's operations.
pub type Result<T, E = Error> = core::result::Result<T, E>;
