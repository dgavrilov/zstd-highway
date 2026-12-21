# zstd-highway

[![crates.io](https://img.shields.io/crates/v/zstd-highway.svg)](https://crates.io/crates/zstd-highway)
[![docs.rs](https://img.shields.io/docsrs/zstd-highway)](https://docs.rs/zstd-highway)
[![CI](https://github.com/dgavrilov/zstd-highway/actions/workflows/ci.yml/badge.svg)](https://github.com/dgavrilov/zstd-highway/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.97-blue)](#requirements)

A [Zstandard] ([RFC 8878]) compressor and decompressor in Rust, with SIMD kernels from Google
[Highway]. It is the zstd codec of [Bun] 1.5.0, taken out of Bun and made to build on stable Rust.

- All of zstd's levels, from −131072 to 22, and every strategy.
- Long-distance matching, dictionaries, checksums, and compression on worker threads.
- Streaming contexts as zstd has them, `std::io` adapters, and whole-buffer helpers.
- Typed parameters named as in the [`zstd`] crate.
- A refused allocation is an `Error`, not an abort.
- Frames that any zstd decoder reads; the benchmark checks each one with libzstd.

## Usage

```toml
[dependencies]
zstd-highway = "0.1"
```

Whole buffers:

```rust
fn main() -> Result<(), zstd_highway::Error> {
    let data = b"Hello, Zstandard! ".repeat(100);
    let frame = zstd_highway::compress_to_vec(&data, 3)?;
    assert_eq!(zstd_highway::decompress_to_vec(&frame)?, data);
    Ok(())
}
```

Streams, with parameters:

```rust
use std::io::{self, Read, Write};

use zstd_highway::CParameter;
use zstd_highway::stream::{read, write};

fn main() -> io::Result<()> {
    let mut encoder = write::Encoder::new(Vec::new(), 19);
    encoder.set_parameter(CParameter::ChecksumFlag(true))?;
    encoder.set_parameter(CParameter::NbWorkers(4))?;
    encoder.write_all(b"Hello, Zstandard!")?;
    let frame = encoder.finish()?;

    let mut text = String::new();
    read::Decoder::new(frame.as_slice()).read_to_string(&mut text)?;
    assert_eq!(text, "Hello, Zstandard!");
    Ok(())
}
```

[`Encoder`] and [`Decoder`] are the contexts underneath, for those who manage the buffers
themselves.

## Performance

All 12 files of the [Silesia corpus] (202 MiB), each compressed and decompressed as a whole
buffer on one thread. Speeds are of the input, over the best of 3 runs (1 at level 19). Every
frame was checked to decompress with libzstd too.

| Level | Library | Ratio | Compression, MiB/s | Decompression, MiB/s |
|---|---|---:|---:|---:|
| 1 | **zstd-highway** | **2.992** | **1071** | **1489** |
| 1 | zstd (libzstd 1.6.0) | 2.894 | 545 | 1219 |
| 1 | ruzstd 0.9.1 | 2.335 | 107 | 413 |
| 3 | **zstd-highway** | **3.244** | **721** | **1333** |
| 3 | zstd (libzstd 1.6.0) | 3.205 | 337 | 1077 |
| 9 | **zstd-highway** | **3.600** | **246** | **1225** |
| 9 | zstd (libzstd 1.6.0) | 3.587 | 73 | 1112 |
| 19 | **zstd-highway** | 3.985 | **29** | **1258** |
| 19 | zstd (libzstd 1.6.0) | **4.007** | 3.8 | 1037 |

AMD Ryzen 7 8700F (Zen 4), Windows 10, Rust 1.100, Clang 20. `ruzstd` compresses only at its
fastest level, which stands for level 1. Results differ between CPUs, and the C++ kernels for
literals need AVX-512 to be taken; run the benchmark on yours:

```sh
ZSTD_HIGHWAY_CORPUS=path/to/silesia cargo bench --bench compare
```

## Requirements

- Rust 1.97 or newer.
- Clang 16 or newer for the encoder's C++ kernels: `clang++`, or `clang-cl` on Windows. The build
  script takes a Clang from `CXX` if there is one. GCC and MSVC cannot compile the kernels, which
  use Clang's vector extensions.

CI tests it on Linux x86_64 and aarch64, macOS on Apple silicon, and Windows x86_64.

The encoder's C++ kernels choose a SIMD target when they run, through Highway's dynamic dispatch.
Two of them, for literals, are only taken where they are faster: x86_64 with AVX-512 VBMI2 and
BF16, such as AMD Zen 4. The frames do not depend on it: x86_64 with AVX-512 and aarch64 were
checked to write the same bytes. The decoder is Rust, with x86_64 and aarch64 assembly.

## How it differs from Bun's code

The codec is Bun's, from its tag `bun-v1.5.0`; the changes are for stable Rust and for a crate of
its own:

- Nightly features are replaced: enum const parameters by `u8` constants, `core::hint` prefetches
  by `_mm_prefetch` and `prfm`, fallible `Box` and `Arc` allocation by small helpers.
- Functions are not aligned to 64 bytes, which stable Rust cannot do.
- Bun's debug-only round-trip check and its build trimming markers are gone, as is everything of
  Bun's runtime.
- The API above is new: typed parameters, `std::io` adapters, one error type.

Its frames were checked to be byte for byte those of Bun's code, at level 22 with long-distance
matching, a checksum, and one or two workers.

## Testing

```sh
cargo test
# The tests that compare with zstd's outputs need Rust loops in place of the C++ kernels.
RUSTFLAGS="--cfg zstd_highway_rust_kernels" cargo test
```

## License

The crate combines code under three licenses; using it means following all three.

- MIT ([LICENSE-MIT](LICENSE-MIT)): Bun's code and this port.
- BSD-3-Clause ([LICENSE-ZSTD](LICENSE-ZSTD)): the codec is derived from zstd 1.5.7.
- Apache-2.0 or BSD-3-Clause ([LICENSE-HIGHWAY](LICENSE-HIGHWAY)): Google Highway, in `native/hwy`.

[Silesia corpus]: https://sun.aei.polsl.pl/~sdeor/index.php?page=silesia
[Zstandard]: https://facebook.github.io/zstd/
[RFC 8878]: https://www.rfc-editor.org/rfc/rfc8878
[Highway]: https://github.com/google/highway
[Bun]: https://bun.com
[`zstd`]: https://crates.io/crates/zstd
[`Encoder`]: https://docs.rs/zstd-highway/latest/zstd_highway/struct.Encoder.html
[`Decoder`]: https://docs.rs/zstd-highway/latest/zstd_highway/struct.Decoder.html
