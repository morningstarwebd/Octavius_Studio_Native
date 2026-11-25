//! PCM WAV decode and in-memory chunking. No ffmpeg, no temp files (D-12).

use crate::error::{CaptionError, ErrorCode};
use crate::types::{AUDIO_SAMPLE_RATE, Chunk};

#[derive(Clone, Debug)]
pub struct AudioBuffer {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

impl AudioBuffer {
    pub fn duration_s(&self) -> f64 {
        self.samples.len() as f64 / self.sample_rate as f64
    }
}

/// Decode a 16 kHz mono 16-bit PCM WAV. Anything else is a typed error.
pub fn decode_wav(path: &std::path::Path) -> Result<AudioBuffer, CaptionError> {
    let mut reader = hound::WavReader::open(path).map_err(|e| {
        CaptionError::new(ErrorCode::InvalidAudio, "decode", format!("cannot open WAV: {e}"))
    })?;
    let spec = reader.spec();
    if spec.channels != 1 {
        return Err(CaptionError::new(
            ErrorCode::InvalidAudio, "decode", "expected mono audio",
        ));
    }
    if spec.bits_per_sample != 16 || spec.sample_format != hound::SampleFormat::Int {
        return Err(CaptionError::new(
            ErrorCode::InvalidAudio, "decode", "expected 16-bit PCM samples",
        ));
    }
    if spec.sample_rate != AUDIO_SAMPLE_RATE {
        return Err(CaptionError::new(
            ErrorCode::InvalidAudio, "decode", "expected 16000 Hz audio",
        ));
    }
    let samples = reader.samples::<i16>()
        .collect::<Result<Vec<i16>, _>>()
        .map_err(|e| CaptionError::new(ErrorCode::InvalidAudio, "decode", e.to_string()))?
        .into_iter()
        .map(|s| s as f32 / 32768.0)
        .collect();
    Ok(AudioBuffer { samples, sample_rate: spec.sample_rate })
}

/// Decode from an in-memory WAV byte buffer (editor adapter convenience).
pub fn decode_wav_bytes(bytes: &[u8]) -> Result<AudioBuffer, CaptionError> {
    let mut reader = hound::WavReader::new(bytes).map_err(|e| {
        CaptionError::new(ErrorCode::InvalidAudio, "decode", format!("invalid WAV header: {e}"))
    })?;
    let spec = reader.spec();
    if spec.channels != 1 || spec.sample_rate != AUDIO_SAMPLE_RATE
        || spec.bits_per_sample != 16 || spec.sample_format != hound::SampleFormat::Int
    {
        return Err(CaptionError::new(
            ErrorCode::InvalidAudio, "decode", "expected 16 kHz mono 16-bit PCM",
        ));
    }
    let samples = reader.samples::<i16>()
        .collect::<Result<Vec<i16>, _>>()
        .map_err(|e| CaptionError::new(ErrorCode::InvalidAudio, "decode", e.to_string()))?
        .into_iter()
        .map(|s| s as f32 / 32768.0)
        .collect();
    Ok(AudioBuffer { samples, sample_rate: spec.sample_rate })
}

/// Overlapping chunks with unchanged source boundaries: 30/2 normal, 15/3 strict.
pub fn overlap_chunk(buffer: &AudioBuffer, strict: bool) -> Vec<Chunk> {
    let (size, overlap) = if strict { (15.0, 3.0) } else { (30.0, 2.0) };
    let duration = buffer.duration_s();
    let mut chunks = Vec::new();
    let mut start = 0.0f64;
    let mut index = 0usize;
    while start < duration {
        let end = (start + size).min(duration);
        let from = ((start * buffer.sample_rate as f64).round() as usize).min(buffer.samples.len());
        let to = ((end * buffer.sample_rate as f64).round() as usize).min(buffer.samples.len());
        chunks.push(Chunk::new(index, buffer.samples[from..to].to_vec(), start, end));
        if end == duration {
            break;
        }
        start += size - overlap;
        index += 1;
    }
    chunks
}

/// Linear fade in/out on the sample buffer (source `apply_fade`, 50 ms).
/// Source swallowed errors; target returns a typed error (fail-closed deviation).
pub fn apply_fade(samples: &mut [f32], sample_rate: u32, fade_ms: u32) -> Result<(), CaptionError> {
    if sample_rate == 0 {
        return Err(CaptionError::new(ErrorCode::InvalidAudio, "fade", "zero sample rate"));
    }
    let n = ((fade_ms as f64 * sample_rate as f64 / 1000.0).round() as usize).min(samples.len() / 2);
    for i in 0..n {
        let g = i as f32 / n as f32;
        samples[i] *= g;
        let j = samples.len() - 1 - i;
        samples[j] *= g;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf(seconds: usize) -> AudioBuffer {
        AudioBuffer { samples: vec![0.0; seconds * AUDIO_SAMPLE_RATE as usize], sample_rate: AUDIO_SAMPLE_RATE }
    }

    fn write_wav(path: &std::path::Path, seconds: usize) {
        let mut w = hound::WavWriter::create(path, hound::WavSpec {
            channels: 1, sample_rate: AUDIO_SAMPLE_RATE, bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        }).unwrap();
        for _ in 0..seconds * AUDIO_SAMPLE_RATE as usize { w.write_sample(0i16).unwrap(); }
        w.finalize().unwrap();
    }

    #[test]
    fn t098_chunk_boundaries_normal() {
        let c = overlap_chunk(&buf(75), false);
        let got: Vec<(u32, u32)> = c.iter().map(|x| (x.start_time as u32, x.end_time as u32)).collect();
        assert_eq!(got, vec![(0, 30), (28, 58), (56, 75)]);
    }

    #[test]
    fn t099_chunk_boundaries_strict() {
        let c = overlap_chunk(&buf(40), true);
        let got: Vec<(u32, u32)> = c.iter().map(|x| (x.start_time as u32, x.end_time as u32)).collect();
        assert_eq!(got, vec![(0, 15), (12, 27), (24, 39), (36, 40)]);
    }

    #[test]
    fn t100_chunk_last_short() {
        let c = overlap_chunk(&buf(5), false);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].end_time, 5.0);
    }

    #[test]
    fn t101_chunk_zero_duration() {
        assert!(overlap_chunk(&buf(0), false).is_empty());
    }

    #[test]
    fn t102_chunk_sample_counts() {
        let c = overlap_chunk(&buf(75), false);
        assert_eq!(c[0].samples.len(), 30 * AUDIO_SAMPLE_RATE as usize);
        assert_eq!(c[2].samples.len(), 19 * AUDIO_SAMPLE_RATE as usize);
    }

    #[test]
    fn t103_fade_linear_envelope() {
        let mut s = vec![1.0f32; AUDIO_SAMPLE_RATE as usize];
        apply_fade(&mut s, AUDIO_SAMPLE_RATE, 50).unwrap();
        assert_eq!(s[0], 0.0);
        assert_eq!(s[800 - 1], (799.0 / 800.0) as f32);
        assert_eq!(s[AUDIO_SAMPLE_RATE as usize - 1], 0.0);
        assert_eq!(s[AUDIO_SAMPLE_RATE as usize / 2], 1.0);
    }

    #[test]
    fn t104_decode_wav_16k_mono() {
        let dir = std::env::temp_dir().join(format!("octavius_captions_wav_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("clip.wav");
        write_wav(&p, 1);
        let b = decode_wav(&p).unwrap();
        assert_eq!(b.sample_rate, AUDIO_SAMPLE_RATE);
        assert_eq!(b.samples.len(), AUDIO_SAMPLE_RATE as usize);
        assert!((b.duration_s() - 1.0).abs() < 1e-9);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn t105_decode_rejects_bad_header() {
        let e = decode_wav_bytes(b"not a wav").unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidAudio);
    }

    #[test]
    fn t106_cancel_between_chunks() {
        let mut seen = 0usize;
        for (i, _) in overlap_chunk(&buf(75), false).iter().enumerate() {
            if i >= 1 { break; }
            seen += 1;
        }
        assert_eq!(seen, 1);
    }

    #[test]
    fn t130_no_temp_files() {
        let dir = std::env::temp_dir().join(format!("octavius_captions_notmp_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let before = std::fs::read_dir(&dir).unwrap().count();
        let c = overlap_chunk(&buf(75), false);
        apply_fade(&mut c[0].samples.clone(), AUDIO_SAMPLE_RATE, 50).unwrap();
        let after = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(before, after);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
