# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.1] - 2026-12-21

### Fixed

- The C++ kernels no longer need the C++ runtime library (libstdc++ or libc++). The crate now
  links for `x86_64-unknown-linux-musl` with a C toolchain only, for example `musl-tools` on
  Ubuntu.

## [0.1.0] - 2026-12-21

The zstd codec of Bun 1.5.0, as a crate of its own on stable Rust.

### Added

- `Encoder` and `Decoder`, streaming contexts with typed `CParameter` and `DParameter`.
- `stream::write::Encoder` and `stream::read::Decoder` for `std::io`, with `copy_encode` and
  `copy_decode`.
- `compress_to_vec` and `decompress_to_vec` for whole buffers.
- Frame inspection: `frame_len`, `frame_content_size`, `decompressed_size`, `may_start_frame`.
- `--cfg zstd_highway_rust_kernels`, which builds Rust loops in place of the C++ kernels.

[Unreleased]: https://github.com/dgavrilov/zstd-highway/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/dgavrilov/zstd-highway/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/dgavrilov/zstd-highway/releases/tag/v0.1.0
