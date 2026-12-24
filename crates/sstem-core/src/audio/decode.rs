//! symphonia decode to planar stereo f32 at the file's own rate (D3: mono duplicated, extra channels dropped).

use std::fs::File;
use std::io::{Cursor, ErrorKind};
use std::path::Path;
use std::sync::Arc;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;

use crate::{Error, Result};

/// Stereo audio at the rate the file carries.
pub(super) struct Raw {
    pub rate: u32,
    pub channels: [Vec<f32>; 2],
}

pub(super) enum Decoded {
    Pcm(Raw),
    /// symphonia has no reader or decoder for it; the reason names what is missing.
    Unsupported(String),
}

pub(super) fn describe_path(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("`.{ext}` file"),
        None => "file without an extension".to_owned(),
    }
}

pub(super) fn decode_path(path: &Path) -> Result<Decoded> {
    let file = File::open(path)
        .map_err(|e| Error::Input(format!("cannot open {}: {e}", path.display())))?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    decode(Box::new(file), &hint, &path.display().to_string())
}

pub(super) fn decode_bytes(bytes: Arc<[u8]>) -> Result<Decoded> {
    decode(Box::new(Cursor::new(bytes)), &Hint::new(), "the input")
}

fn decode(source: Box<dyn MediaSource>, hint: &Hint, what: &str) -> Result<Decoded> {
    let mss = MediaSourceStream::new(source, Default::default());
    let mut format = match symphonia::default::get_probe().probe(
        hint,
        mss,
        FormatOptions::default(),
        MetadataOptions::default(),
    ) {
        Ok(format) => format,
        Err(SymphoniaError::Unsupported(reason)) => {
            return Ok(Decoded::Unsupported(reason.to_owned()));
        }
        Err(e) => return Err(Error::Input(format!("cannot read {what}: {e}"))),
    };
    let Some(track) = format.default_track(TrackType::Audio) else {
        return Ok(Decoded::Unsupported("no decodable audio track".to_owned()));
    };
    let Some(params) = track.codec_params.as_ref().and_then(|p| p.audio()) else {
        return Ok(Decoded::Unsupported("no audio codec parameters".to_owned()));
    };
    let mut decoder = match symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
    {
        Ok(decoder) => decoder,
        Err(SymphoniaError::Unsupported(reason)) => {
            return Ok(Decoded::Unsupported(reason.to_owned()));
        }
        Err(e) => return Err(Error::Input(format!("cannot decode {what}: {e}"))),
    };
    let track_id = track.id;

    let mut rate = 0;
    let mut channels: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
    let mut planes: Vec<Vec<f32>> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            // Some readers signal the end of the stream as an unexpected EOF.
            Err(SymphoniaError::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(Error::Input(format!("cannot read {what}: {e}"))),
        };
        if packet.track_id != track_id {
            continue;
        }
        let buffer = match decoder.decode(&packet) {
            Ok(buffer) => buffer,
            // A corrupt packet costs a glitch, not the whole song.
            Err(SymphoniaError::DecodeError(_) | SymphoniaError::IoError(_)) => continue,
            Err(e) => return Err(Error::Input(format!("cannot decode {what}: {e}"))),
        };
        if rate == 0 {
            rate = buffer.spec().rate();
        }
        buffer.copy_to_vecs_planar::<f32>(&mut planes);
        match planes.as_slice() {
            [] => {}
            [mono] => {
                channels[0].extend_from_slice(mono);
                channels[1].extend_from_slice(mono);
            }
            [left, right, ..] => {
                channels[0].extend_from_slice(left);
                channels[1].extend_from_slice(right);
            }
        }
    }
    if rate == 0 || channels[0].is_empty() {
        return Err(Error::Input(format!("{what} holds no audio")));
    }
    Ok(Decoded::Pcm(Raw { rate, channels }))
}
