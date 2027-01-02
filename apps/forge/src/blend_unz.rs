use engine_api::ApiError;

const MAX_BYTES: usize = 3 << 30;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

pub fn unzstd(src: &[u8]) -> Result<Vec<u8>, ApiError> {
    use ruzstd::decoding::errors::{FrameDecoderError, ReadFrameHeaderError};
    use ruzstd::decoding::{BlockDecodingStrategy, FrameDecoder};
    let mut dec = FrameDecoder::new();
    let mut input = src;
    let mut out: Vec<u8> = Vec::new();
    while !input.is_empty() {
        match dec.init(&mut input) {
            Ok(()) => {}
            Err(FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::SkipFrame { length, .. })) => {
                input = input.get(length as usize..).ok_or_else(|| bad("A skippable zstd frame is longer than the file"))?;
                continue;
            }
            Err(e) => return Err(bad(format!("Cannot decompress zstd: {e}"))),
        }
        loop {
            dec.decode_blocks(&mut input, BlockDecodingStrategy::UptoBytes(1 << 20)).map_err(|e| bad(format!("Cannot decompress zstd: {e}")))?;
            if let Some(v) = dec.collect() {
                out.extend_from_slice(&v);
            }
            if out.len() > MAX_BYTES {
                return Err(bad(format!("More than {} GB after decompression. Not read", MAX_BYTES >> 30)));
            }
            if dec.is_finished() {
                if let Some(v) = dec.collect() {
                    out.extend_from_slice(&v);
                }
                break;
            }
        }
    }
    Ok(out)
}
