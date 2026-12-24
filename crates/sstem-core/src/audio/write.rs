//! WAV (32-bit float), FLAC (24-bit), MP3 (320 kbps CBR) and M4A (AAC-LC 256 kbps, through ffmpeg) writers. Each
//! output goes to `<name>.part` and is renamed (D5).

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Stdio};

use flacenc::component::BitRepr;
use flacenc::error::Verify;
use mp3lame_encoder::{Bitrate, Builder, DualPcm, FlushGap, Quality, max_required_buffer_size};
use sstem_runtime::{Cache, Event, hidden_command};

use super::{Pcm, SAMPLE_RATE};
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Wav,
    Flac,
    Mp3,
    M4a,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
        }
    }
}

/// Writes `pcm` to `path`. On failure neither `path` nor `<path>.part` is left behind. M4A runs ffmpeg on PATH;
/// downloads nothing.
pub fn write(path: &Path, pcm: &Pcm, format: Format) -> Result<()> {
    write_using(path, pcm, format, || Ok(sstem_runtime::on_path("ffmpeg")))
}

/// [`write`] that may fetch ffmpeg into `cache` (`None`: `Cache::from_env()`) when PATH has none.
pub fn write_with(
    path: &Path,
    pcm: &Pcm,
    format: Format,
    cache: Option<&Cache>,
    events: &mut dyn FnMut(Event),
) -> Result<()> {
    write_using(path, pcm, format, || super::fetched(cache, events))
}

/// Fetches what writing `format` needs (ffmpeg for M4A, nothing otherwise), so that a download or its failure comes
/// before the separation rather than after it.
pub fn prepare_write(
    format: Format,
    cache: Option<&Cache>,
    events: &mut dyn FnMut(Event),
) -> Result<()> {
    if format == Format::M4a {
        require(super::fetched(cache, events)?)?;
    }
    Ok(())
}

/// `ffmpeg` is only asked for by M4A.
fn write_using(
    path: &Path,
    pcm: &Pcm,
    format: Format,
    ffmpeg: impl FnOnce() -> Result<Option<PathBuf>>,
) -> Result<()> {
    let part = part_path(path);
    let result = match format {
        Format::Wav => write_wav(&part, pcm),
        Format::Flac => write_flac(&part, pcm),
        Format::Mp3 => write_mp3(&part, pcm),
        Format::M4a => ffmpeg()
            .and_then(require)
            .and_then(|program| write_m4a(&program, &part, pcm)),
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

fn write_mp3(part: &Path, pcm: &Pcm) -> Result<()> {
    let failed = |e: &dyn std::fmt::Display| Error::output(part, format!("MP3 encode: {e}"));
    let mut builder = Builder::new().ok_or_else(|| failed(&"out of memory"))?;
    builder.set_num_channels(2).map_err(|e| failed(&e))?;
    builder
        .set_sample_rate(SAMPLE_RATE)
        .map_err(|e| failed(&e))?;
    builder
        .set_brate(Bitrate::Kbps320)
        .map_err(|e| failed(&e))?;
    builder
        .set_quality(Quality::NearBest)
        .map_err(|e| failed(&e))?;
    let mut encoder = builder.build().map_err(|e| failed(&e))?;

    // The final flush needs 7,200 bytes of its own.
    let mut mp3 = Vec::with_capacity(max_required_buffer_size(pcm.frames()) + 7_200);
    let input = DualPcm {
        left: pcm.channels[0].as_slice(),
        right: pcm.channels[1].as_slice(),
    };
    encoder
        .encode_to_vec(input, &mut mp3)
        .map_err(|e| failed(&e))?;
    encoder
        .flush_to_vec::<FlushGap>(&mut mp3)
        .map_err(|e| failed(&e))?;
    // LAME left an empty first frame for this tag; it records the encoder delay and padding for gapless playback.
    let mut tag = Vec::with_capacity(encoder.lame_tag_size());
    encoder.lame_tag_encode_to_vec(&mut tag);
    if let Some(frame) = mp3.get_mut(..tag.len()) {
        frame.copy_from_slice(&tag);
    }
    fs::write(part, mp3).map_err(|e| Error::output(part, e))
}

fn require(ffmpeg: Option<PathBuf>) -> Result<PathBuf> {
    ffmpeg.ok_or_else(|| {
        let how = if cfg!(target_os = "macos") {
            "install it on PATH (brew install ffmpeg); sstem does not fetch it on macOS"
        } else {
            "install it on PATH"
        };
        Error::Input(format!("M4A output needs ffmpeg: {how}"))
    })
}

fn write_m4a(ffmpeg: &Path, part: &Path, pcm: &Pcm) -> Result<()> {
    let failed = |e: &dyn std::fmt::Display| Error::output(part, format!("M4A encode: {e}"));
    // `file:` keeps a name with a leading `-` or a `:` from reading as an option or a protocol.
    let mut target = OsString::from("file:");
    target.push(part);
    let mut child = hidden_command(ffmpeg)
        .args(["-v", "error", "-y", "-f", "f32le", "-ar"])
        .arg(SAMPLE_RATE.to_string())
        .args(["-ac", "2", "-i", "pipe:0", "-c:a", "aac", "-b:a", "256k"])
        // `-f mp4`: the `.part` name does not tell ffmpeg the container.
        .args(["-movflags", "+faststart", "-f", "mp4"])
        .arg(target)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| failed(&e))?;
    let stdin = child.stdin.take();
    let (fed, output) = std::thread::scope(|scope| {
        // Feed on a thread: ffmpeg can fill stderr while it still reads, so one thread doing both can deadlock.
        let feeder = scope.spawn(move || stdin.map_or(Ok(()), |stdin| feed(stdin, pcm)));
        let output = child.wait_with_output();
        (feeder.join(), output)
    });
    let output = output.map_err(|e| failed(&e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(failed(&stderr.lines().last().unwrap_or("ffmpeg failed")));
    }
    // ffmpeg succeeding on a cut-off input would leave a short file.
    fed.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        .map_err(|e| failed(&e))
}

/// Interleaved f32le, clamped to [-1, 1]. Dropping `stdin` on return is ffmpeg's end of input.
fn feed(stdin: ChildStdin, pcm: &Pcm) -> io::Result<()> {
    let mut stdin = BufWriter::new(stdin);
    for (left, right) in pcm.channels[0].iter().zip(&pcm.channels[1]) {
        for sample in [left, right] {
            stdin.write_all(&sample.clamp(-1.0, 1.0).to_le_bytes())?;
        }
    }
    stdin.flush()
}

/// Scale by 2^23 like symphonia's decode, so a round trip returns exactly these values.
fn quantise_24(sample: f32) -> i32 {
    (f64::from(sample) * 8_388_608.0)
        .round()
        .clamp(-8_388_608.0, 8_388_607.0) as i32
}
