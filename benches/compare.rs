//! Compares this crate with `zstd` (libzstd) and `ruzstd` on a corpus, and prints Markdown tables.
//!
//! ```text
//! ZSTD_HIGHWAY_CORPUS=path/to/silesia cargo bench --bench compare
//! ```
//!
//! Each file is compressed and decompressed as a whole buffer on one thread. A time is the best
//! of a few runs; a speed is the size of the input over the sum of the times.

use std::hint::black_box;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::{env, fs};

use ruzstd::decoding::FrameDecoder;
use ruzstd::encoding::CompressionLevel;

const MIB: f64 = (1 << 20) as f64;

#[derive(Clone, Copy, PartialEq)]
enum Library {
    Highway,
    LibZstd,
    Ruzstd,
}

impl Library {
    fn name(self) -> &'static str {
        match self {
            Self::Highway => "zstd-highway",
            Self::LibZstd => "zstd (libzstd)",
            Self::Ruzstd => "ruzstd",
        }
    }

    fn compress(self, data: &[u8], level: i32) -> Vec<u8> {
        match self {
            Self::Highway => zstd_highway::compress_to_vec(data, level).expect("compressed"),
            Self::LibZstd => zstd::bulk::compress(data, level).expect("compressed"),
            Self::Ruzstd => {
                assert_eq!(level, 1, "ruzstd compresses only at its fastest level");
                ruzstd::encoding::compress_to_vec(data, CompressionLevel::Fastest)
            }
        }
    }

    fn decompress(self, frame: &[u8], len: usize) -> Vec<u8> {
        match self {
            Self::Highway => zstd_highway::decompress_to_vec(frame).expect("decompressed"),
            Self::LibZstd => zstd::bulk::decompress(frame, len).expect("decompressed"),
            Self::Ruzstd => {
                let mut out = Vec::with_capacity(len);
                FrameDecoder::new()
                    .decode_all_to_vec(frame, &mut out)
                    .expect("decompressed");
                out
            }
        }
    }
}

/// The best time of `runs`, and the last result.
fn best_of<T>(runs: usize, mut run: impl FnMut() -> T) -> (Duration, T) {
    let mut best = Duration::MAX;
    let mut result = None;
    for _ in 0..runs {
        let start = Instant::now();
        let value = black_box(run());
        best = best.min(start.elapsed());
        result = Some(value);
    }
    (best, result.expect("at least one run"))
}

struct Row {
    library: Library,
    ratio: f64,
    compress: f64,
    decompress: f64,
}

fn measure(files: &[(String, Vec<u8>)], library: Library, level: i32) -> Row {
    let runs = if level >= 19 { 1 } else { 3 };
    let (mut input, mut output) = (0, 0);
    let (mut compress_time, mut decompress_time) = (Duration::ZERO, Duration::ZERO);
    for (name, data) in files {
        let (time, frame) = best_of(runs, || library.compress(data, level));
        compress_time += time;
        let (time, decoded) = best_of(5, || library.decompress(&frame, data.len()));
        decompress_time += time;
        // Every library reads what every other one writes.
        assert!(decoded == *data, "{} at {level}: {name}", library.name());
        assert!(zstd::bulk::decompress(&frame, data.len()).expect("decoded by libzstd") == *data);
        (input, output) = (input + data.len(), output + frame.len());
    }
    let speed = |time: Duration| input as f64 / MIB / time.as_secs_f64();
    Row {
        library,
        ratio: input as f64 / output as f64,
        compress: speed(compress_time),
        decompress: speed(decompress_time),
    }
}

fn main() {
    let corpus = env::var_os("ZSTD_HIGHWAY_CORPUS").map(PathBuf::from);
    let Some(corpus) = corpus.filter(|it| it.is_dir()) else {
        eprintln!("Set ZSTD_HIGHWAY_CORPUS to a directory of files, such as the Silesia corpus.");
        return;
    };
    let mut files: Vec<_> = fs::read_dir(&corpus)
        .expect("a readable corpus")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.is_file())
        .map(|path| {
            let name = path
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned();
            (name, fs::read(&path).expect("a readable file"))
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let total: usize = files.iter().map(|(_, data)| data.len()).sum();
    println!("{} files, {:.1} MiB\n", files.len(), total as f64 / MIB);

    let levels: Vec<i32> = env::var("ZSTD_HIGHWAY_LEVELS")
        .map(|it| {
            it.split(',')
                .map(|level| level.trim().parse().expect("a level"))
                .collect()
        })
        .unwrap_or_else(|_| vec![1, 3, 9, 19]);
    println!("| Level | Library | Ratio | Compression, MiB/s | Decompression, MiB/s |");
    println!("|---|---|---:|---:|---:|");
    for level in levels {
        let mut libraries = vec![Library::Highway, Library::LibZstd];
        if level == 1 {
            libraries.push(Library::Ruzstd);
        }
        for library in libraries {
            let row = measure(&files, library, level);
            println!(
                "| {level} | {} | {:.3} | {:.1} | {:.1} |",
                row.library.name(),
                row.ratio,
                row.compress,
                row.decompress
            );
        }
    }
}
