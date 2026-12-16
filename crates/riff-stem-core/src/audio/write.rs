//! WAV (32-bit float) and FLAC (24-bit) writers. Each output goes to `<name>.part` and is renamed (D5).

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use flacenc::component::BitRepr;
use flacenc::error::Verify;

use super::{Pcm, SAMPLE_RATE};
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Wav,
    Flac,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
        }
    }
}

/// Writes `pcm` to `path`. On failure neither `path` nor `<path>.part` is left behind.
pub fn write(path: &Path, pcm: &Pcm, format: Format) -> Result<()> {
    let part = part_path(path);
    let result = match format {
        Format::Wav => write_wav(&part, pcm),
        Format::Flac => write_flac(&part, pcm),
    }
    .and_then(|()| fs::rename(&part, path).map_err(|e| Error::output(path, e)));
    if result.is_err() {
        // Best effort: the write error is the one worth reporting.
        let _ = fs::remove_file(&part);
    }
    result
}

fn part_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

fn write_wav(part: &Path, pcm: &Pcm) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let file = File::create(part).map_err(|e| Error::output(part, e))?;
    let mut writer =
        hound::WavWriter::new(BufWriter::new(file), spec).map_err(|e| Error::output(part, e))?;
    for (left, right) in pcm.channels[0].iter().zip(&pcm.channels[1]) {
        writer
            .write_sample(*left)
            .map_err(|e| Error::output(part, e))?;
        writer
            .write_sample(*right)
            .map_err(|e| Error::output(part, e))?;
    }
    writer.finalize().map_err(|e| Error::output(part, e))
}

fn write_flac(part: &Path, pcm: &Pcm) -> Result<()> {
    let samples: Vec<i32> = pcm.channels[0]
        .iter()
        .zip(&pcm.channels[1])
        .flat_map(|(left, right)| [quantise_24(*left), quantise_24(*right)])
        .collect();
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, e)| Error::output(part, format!("FLAC encoder config: {e}")))?;
    let source = flacenc::source::MemSource::from_samples(&samples, 2, 24, SAMPLE_RATE as usize);
    let mut stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|e| Error::output(part, format!("FLAC encode: {e}")))?;
    // flacenc counts the short last frame as the minimum block size; the spec excludes it, and
    // symphonia refuses to sync a stream whose minimum and maximum differ but whose frames are fixed.
    if pcm.frames() > config.block_size {
        stream
            .stream_info_mut()
            .set_block_sizes(config.block_size, config.block_size)
            .map_err(|e| Error::output(part, format!("FLAC stream info: {e}")))?;
    }
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|e| Error::output(part, format!("FLAC encode: {e}")))?;
    let mut file = File::create(part).map_err(|e| Error::output(part, e))?;
    file.write_all(sink.as_slice())
        .map_err(|e| Error::output(part, e))
}

/// Scale by 2^23 like symphonia's decode, so a round trip returns exactly these values.
fn quantise_24(sample: f32) -> i32 {
    (f64::from(sample) * 8_388_608.0)
        .round()
        .clamp(-8_388_608.0, 8_388_607.0) as i32
}
