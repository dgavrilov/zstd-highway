//! The documented API: whole buffers, `std::io` streams and typed parameters.

use std::io::{self, Read, Write};

use zstd_highway::stream::{copy_decode, copy_encode, read, write};
use zstd_highway::{
    CParameter, ContentSize, DParameter, Error, FrameFormat, compress_to_vec, decompress_to_vec,
    decompressed_size,
};

/// "abc", with its size in the header.
const ABC: &[u8] = b"\x28\xb5\x2f\xfd\x20\x03\x19\x00\x00abc";
/// "abc", without.
const ABC_WITHOUT_SIZE: &[u8] = b"\x28\xb5\x2f\xfd\x00\x00\x19\x00\x00abc";
/// What `decompress_to_vec` reserves at most for a size in a header.
const PREALLOCATED_MAX: usize = 16 << 20;
const MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];

/// Words of a few letters, so that there is something to compress.
fn text(len: usize) -> Vec<u8> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let word = (state >> 33) % 64;
        out.extend_from_slice(format!("w{word} ").as_bytes());
    }
    out.truncate(len);
    out
}

fn compress_stream(data: &[u8], parameters: &[CParameter], piece: usize) -> io::Result<Vec<u8>> {
    let mut encoder = write::Encoder::new(Vec::new(), 3);
    for &parameter in parameters {
        encoder.set_parameter(parameter)?;
    }
    for chunk in data.chunks(piece.max(1)) {
        encoder.write_all(chunk)?;
    }
    encoder.finish()
}

fn decompress_stream(frames: &[u8], piece: usize) -> io::Result<Vec<u8>> {
    let mut decoder = read::Decoder::new(frames);
    let (mut out, mut buffer) = (Vec::new(), vec![0; piece]);
    loop {
        match decoder.read(&mut buffer)? {
            0 => return Ok(out),
            len => out.extend_from_slice(&buffer[..len]),
        }
    }
}

#[test]
fn whole_buffers_round_trip_at_any_size_and_level() -> Result<(), Error> {
    let zeros = vec![0; PREALLOCATED_MAX + 1];
    for data in [&[][..], b"a", &text(100_000), &zeros] {
        for level in [-5, 1, 3, 19] {
            let frame = compress_to_vec(data, level)?;
            assert!(
                decompress_to_vec(&frame)? == data,
                "{} bytes at {level}",
                data.len()
            );
        }
    }
    Ok(())
}

#[test]
fn frames_decompress_one_after_the_other() {
    let frames = [ABC, ABC_WITHOUT_SIZE, ABC].concat();
    assert_eq!(decompress_to_vec(&frames).as_deref(), Ok(&b"abcabcabc"[..]));
}

#[test]
fn skippable_frames_are_skipped() {
    let skippable = [&[0x50, 0x2a, 0x4d, 0x18], &3_u32.to_le_bytes()[..], b"xyz"].concat();
    let frames = [&skippable[..], ABC].concat();
    assert_eq!(decompress_to_vec(&frames).as_deref(), Ok(&b"abc"[..]));
}

#[test]
fn nothing_decompresses_to_nothing() {
    assert_eq!(decompress_to_vec(&[]), Ok(Vec::new()));
}

#[test]
fn a_frame_cut_short_is_an_error() {
    for cut in [&ABC_WITHOUT_SIZE[..11], &ABC[..11]] {
        assert!(decompress_to_vec(cut).is_err());
    }
    assert_eq!(
        decompress_to_vec(&ABC_WITHOUT_SIZE[..11]),
        Err(Error::SrcSizeWrong)
    );
}

#[test]
fn what_is_not_a_frame_is_an_error() {
    assert!(decompress_to_vec(b"not a frame").is_err());
    assert!(decompress_to_vec(&[ABC, b"garbage"].concat()).is_err());
}

#[test]
fn sizes_in_headers_are_summed() {
    assert_eq!(
        decompressed_size(&[ABC, ABC].concat()),
        ContentSize::Known(6)
    );
    assert_eq!(decompressed_size(ABC_WITHOUT_SIZE), ContentSize::Unknown);
}

#[test]
fn a_size_larger_than_the_content_is_refused() {
    let mut frame = compress_to_vec(b"abc", 1).unwrap();
    // The single-segment size is the byte after the frame header descriptor.
    frame[5] = 200;
    assert!(decompress_to_vec(&frame).is_err());
}

#[test]
fn streams_round_trip_in_pieces_of_any_size() -> io::Result<()> {
    let data = text(300_000);
    for (write_piece, read_piece) in [(1, 1), (7, 3), (4096, 100_000), (1 << 20, 1 << 20)] {
        let data = &data[..if write_piece == 1 { 5000 } else { data.len() }];
        let frames = compress_stream(data, &[], write_piece)?;
        assert!(decompress_stream(&frames, read_piece)? == data);
    }
    Ok(())
}

#[test]
fn a_flush_makes_what_was_written_decodable() -> io::Result<()> {
    let mut encoder = write::Encoder::new(Vec::new(), 3);
    encoder.write_all(b"first part")?;
    encoder.flush()?;
    let flushed = encoder.get_ref().clone();
    let mut decoder = read::Decoder::new(flushed.as_slice());
    let mut part = [0; 10];
    decoder.read_exact(&mut part)?;
    assert_eq!(&part, b"first part");
    encoder.write_all(b", second part")?;
    let frame = encoder.finish()?;
    assert_eq!(decompress_stream(&frame, 64)?, b"first part, second part");
    Ok(())
}

#[test]
fn a_stream_cut_short_ends_unexpectedly() -> io::Result<()> {
    let frame = compress_stream(&text(10_000), &[], 1000)?;
    let error = decompress_stream(&frame[..frame.len() - 3], 512).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    Ok(())
}

#[test]
fn streams_read_one_frame_after_the_other() -> io::Result<()> {
    let frames = [compress_to_vec(b"one ", 1)?, compress_to_vec(b"two", 19)?].concat();
    assert_eq!(decompress_stream(&frames, 2)?, b"one two");
    Ok(())
}

#[test]
fn a_dictionary_is_needed_to_decode_what_it_encoded() -> io::Result<()> {
    let dictionary = text(4096);
    let data = text(5000);
    let mut encoder = write::Encoder::with_dictionary(Vec::new(), 3, &dictionary)?;
    encoder.write_all(&data)?;
    let frame = encoder.finish()?;
    let mut decoded = Vec::new();
    read::Decoder::with_dictionary(frame.as_slice(), &dictionary)?.read_to_end(&mut decoded)?;
    assert!(decoded == data);
    assert!(decompress_stream(&frame, 4096).is_err());
    Ok(())
}

#[test]
fn parameters_reach_the_frame_header() -> io::Result<()> {
    let data = text(1000);
    let plain = compress_stream(&data, &[], 1000)?;
    let checked = compress_stream(&data, &[CParameter::ChecksumFlag(true)], 1000)?;
    let checksum_flag = 1 << 2;
    assert_eq!(
        (plain[4] & checksum_flag, checked[4] & checksum_flag),
        (0, checksum_flag)
    );
    assert_eq!(checked.len(), plain.len() + 4);
    let magicless = compress_stream(&data, &[CParameter::Format(FrameFormat::Magicless)], 1000)?;
    assert_ne!(magicless[..4], MAGIC);
    assert_eq!(decompress_stream(&checked, 100)?, data);
    Ok(())
}

#[test]
fn parameters_out_of_range_are_refused() {
    let mut encoder = zstd_highway::Encoder::new(3);
    for parameter in [CParameter::WindowLog(40), CParameter::NbWorkers(u32::MAX)] {
        assert_eq!(
            encoder.set_parameter(parameter),
            Err(Error::ParameterOutOfBound)
        );
    }
    let mut decoder = zstd_highway::Decoder::new();
    assert_eq!(
        decoder.set_parameter(DParameter::WindowLogMax(5)),
        Err(Error::ParameterOutOfBound)
    );
}

#[test]
fn parameters_wait_for_the_next_frame() -> io::Result<()> {
    let mut encoder = write::Encoder::new(Vec::new(), 3);
    encoder.write_all(b"started")?;
    let error = encoder
        .set_parameter(CParameter::ChecksumFlag(true))
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    Ok(())
}

#[test]
fn a_window_larger_than_allowed_is_refused() -> io::Result<()> {
    let data = text(1 << 20);
    let frame = compress_stream(
        &data,
        &[
            CParameter::WindowLog(20),
            CParameter::ContentSizeFlag(false),
        ],
        1 << 16,
    )?;
    let mut decoder = read::Decoder::new(frame.as_slice());
    decoder.set_parameter(DParameter::WindowLogMax(10))?;
    let error = decoder.read_to_end(&mut Vec::new()).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    Ok(())
}

#[test]
fn workers_write_frames_that_decode() -> io::Result<()> {
    let data = text(3 << 20);
    let parameters = [
        CParameter::NbWorkers(2),
        CParameter::JobSize(512 << 10),
        CParameter::ChecksumFlag(true),
    ];
    let frame = compress_stream(&data, &parameters, 1 << 16)?;
    assert!(decompress_to_vec(&frame)? == data);
    Ok(())
}

#[test]
fn copies_between_streams_round_trip() -> io::Result<()> {
    let data = text(200_000);
    let (mut frame, mut decoded) = (Vec::new(), Vec::new());
    copy_encode(data.as_slice(), &mut frame, 5)?;
    copy_decode(frame.as_slice(), &mut decoded)?;
    assert!(decoded == data);
    Ok(())
}

#[test]
fn codecs_can_move_to_other_threads() {
    fn send<T: Send>() {}
    fn send_and_sync<T: Send + Sync>() {}
    send::<zstd_highway::Encoder>();
    send::<zstd_highway::Decoder>();
    send::<write::Encoder<Vec<u8>>>();
    send::<read::Decoder<io::BufReader<std::fs::File>>>();
    send_and_sync::<Error>();
    send_and_sync::<zstd_highway::Dictionary<'_>>();
}

#[test]
fn errors_become_io_errors_of_a_fitting_kind() {
    let kind = |error: Error| io::Error::from(error).kind();
    assert_eq!(kind(Error::MemoryAllocation), io::ErrorKind::OutOfMemory);
    assert_eq!(kind(Error::CorruptionDetected), io::ErrorKind::InvalidData);
    assert_eq!(
        kind(Error::ParameterOutOfBound),
        io::ErrorKind::InvalidInput
    );
}
