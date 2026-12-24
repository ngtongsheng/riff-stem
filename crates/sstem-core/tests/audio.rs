use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::process::Command;

use sstem_core::ErrorKind;
use sstem_core::audio::{Format, Pcm, SAMPLE_RATE, load_bytes, load_path, write};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/golden/core")
        .join(name)
}

fn ffmpeg_available() -> bool {
    Command::new("ffmpeg").arg("-version").output().is_ok()
}

/// Goertzel power of `signal` at `freq` Hz, normalised by length so tones of any length compare.
fn power_at(signal: &[f32], freq: f64) -> f64 {
    let w = TAU * freq / f64::from(SAMPLE_RATE);
    let coeff = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for &x in signal {
        let s0 = f64::from(x) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let n = signal.len() as f64;
    (s1 * s1 + s2 * s2 - coeff * s1 * s2) / (n * n)
}

/// Left carries 1 kHz and right 2 kHz: each channel holds its tone at least 25 dB above the other tone
/// (Opus at 32 kbps leaks about 30 dB).
fn assert_stereo_tones(pcm: &Pcm, name: &str) {
    let mid = pcm.frames() / 4..pcm.frames() * 3 / 4;
    let (left, right) = (&pcm.channels[0][mid.clone()], &pcm.channels[1][mid]);
    let db = |a: f64, b: f64| 10.0 * (a / b).log10();
    assert!(
        db(power_at(left, 1000.0), power_at(left, 2000.0)) > 25.0,
        "{name}: left is not 1 kHz"
    );
    assert!(
        db(power_at(right, 2000.0), power_at(right, 1000.0)) > 25.0,
        "{name}: right is not 2 kHz"
    );
    assert!(power_at(left, 1000.0) > 1e-4, "{name}: left too quiet");
}

#[test]
fn decodes_every_symphonia_format_to_44k_stereo() {
    // Lossy codecs pad the start and end: allow up to 2,500 frames either way.
    for name in [
        "tone-48k-stereo.wav",
        "tone-48k-stereo.flac",
        "tone-48k-stereo.mp3",
        "tone-48k-stereo.ogg",
        "tone-48k-stereo.m4a",
    ] {
        let pcm = load_path(&fixture(name)).unwrap();
        assert_eq!(pcm.channels[0].len(), pcm.channels[1].len(), "{name}");
        assert!(
            pcm.frames().abs_diff(44_100) <= 2_500,
            "{name}: {} frames",
            pcm.frames()
        );
        assert_stereo_tones(&pcm, name);
    }
}

#[test]
fn lossless_inputs_keep_exact_length() {
    for name in ["tone-48k-stereo.wav", "tone-48k-stereo.flac"] {
        assert_eq!(
            load_path(&fixture(name)).unwrap().frames(),
            44_100,
            "{name}"
        );
    }
}

#[test]
fn opus_decodes_through_ffmpeg() {
    let path = fixture("tone-48k-stereo.opus");
    if !ffmpeg_available() {
        eprintln!("skip: ffmpeg not on PATH");
        let err = load_path(&path).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Input);
        assert!(err.to_string().contains("ffmpeg on PATH"), "{err}");
        return;
    }
    let pcm = load_path(&path).unwrap();
    assert!(
        pcm.frames().abs_diff(44_100) <= 2_500,
        "{} frames",
        pcm.frames()
    );
    assert_stereo_tones(&pcm, "opus");

    let from_bytes = load_bytes(&std::fs::read(&path).unwrap()).unwrap();
    assert!(from_bytes.frames().abs_diff(44_100) <= 2_500);
    assert_stereo_tones(&from_bytes, "opus bytes");
}

#[test]
fn bytes_decode_like_the_path() {
    let path = fixture("tone-48k-stereo.flac");
    assert_eq!(
        load_bytes(&std::fs::read(&path).unwrap()).unwrap(),
        load_path(&path).unwrap()
    );
}

#[test]
fn mono_is_duplicated_and_resampled() {
    let pcm = load_path(&fixture("tone-22k-mono.wav")).unwrap();
    assert_eq!(pcm.channels[0], pcm.channels[1]);
    assert_eq!(pcm.frames(), 22_050);
    let mid = &pcm.channels[0][pcm.frames() / 4..pcm.frames() * 3 / 4];
    assert!(power_at(mid, 1000.0) > 100.0 * power_at(mid, 2000.0));
}

#[test]
fn more_than_two_channels_keep_the_first_two() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quad.wav");
    let spec = hound::WavSpec {
        channels: 4,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for _ in 0..1000 {
        for value in [0.1f32, 0.2, 0.3, 0.4] {
            writer.write_sample(value).unwrap();
        }
    }
    writer.finalize().unwrap();
    let pcm = load_path(&path).unwrap();
    assert!(pcm.channels[0].iter().all(|&s| s == 0.1));
    assert!(pcm.channels[1].iter().all(|&s| s == 0.2));
}

#[test]
fn resampled_sine_matches_the_analytic_sine() {
    let dir = tempfile::tempdir().unwrap();
    for rate in [48_000u32, 22_050, 32_000, 96_000] {
        let path = dir.path().join(format!("sine{rate}.wav"));
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        for n in 0..rate * 2 {
            writer
                .write_sample((0.5 * (TAU * 1000.0 * f64::from(n) / f64::from(rate)).sin()) as f32)
                .unwrap();
        }
        writer.finalize().unwrap();

        let pcm = load_path(&path).unwrap();
        assert_eq!(pcm.frames(), 88_200, "{rate} Hz");
        let edge = 2_000;
        let (mut signal, mut noise) = (0.0f64, 0.0f64);
        for (n, &got) in pcm.channels[0]
            .iter()
            .enumerate()
            .take(pcm.frames() - edge)
            .skip(edge)
        {
            let want = 0.5 * (TAU * 1000.0 * n as f64 / f64::from(SAMPLE_RATE)).sin();
            signal += want * want;
            noise += (f64::from(got) - want).powi(2);
        }
        let snr = 10.0 * (signal / noise).log10();
        // The task bar is 48 kHz at 60 dB; other rates only need to show the delay is compensated.
        let bar = if rate == 48_000 { 60.0 } else { 50.0 };
        assert!(snr >= bar, "{rate} Hz: SNR {snr:.1} dB");
    }
}

fn test_pcm() -> Pcm {
    let wave = |freq: f64| -> Vec<f32> {
        (0..30_000)
            .map(|n| (0.8 * (TAU * freq * f64::from(n) / 44_100.0).sin()) as f32)
            .collect()
    };
    let mut pcm = Pcm {
        channels: [wave(440.0), wave(660.0)],
    };
    // Full-scale and out-of-range samples exercise the clamp.
    pcm.channels[0][0] = 1.0;
    pcm.channels[0][1] = -1.0;
    pcm.channels[1][0] = 1.5;
    pcm
}

#[test]
fn wav_round_trip_is_exact() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.wav");
    let pcm = test_pcm();
    write(&path, &pcm, Format::Wav).unwrap();
    assert_eq!(load_path(&path).unwrap(), pcm);
    assert!(!dir.path().join("out.wav.part").exists());
}

#[test]
fn flac_round_trip_is_exact_after_24_bit_quantising() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.flac");
    let pcm = test_pcm();
    write(&path, &pcm, Format::Flac).unwrap();

    let quantise = |s: f32| {
        ((f64::from(s) * 8_388_608.0)
            .round()
            .clamp(-8_388_608.0, 8_388_607.0)
            / 8_388_608.0) as f32
    };
    let expected = Pcm {
        channels: pcm
            .channels
            .clone()
            .map(|c| c.into_iter().map(quantise).collect()),
    };
    assert_eq!(load_path(&path).unwrap(), expected);
    assert!(!dir.path().join("out.flac.part").exists());
}

#[test]
fn mp3_round_trip_keeps_duration_and_signal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.mp3");
    let pcm = test_pcm();
    write(&path, &pcm, Format::Mp3).unwrap();

    let decoded = load_path(&path).unwrap();
    let tenth = SAMPLE_RATE as usize / 10;
    assert!(
        decoded.frames().abs_diff(pcm.frames()) <= tenth,
        "{} frames",
        decoded.frames()
    );
    let mid = decoded.frames() / 4..decoded.frames() * 3 / 4;
    assert!(power_at(&decoded.channels[0][mid.clone()], 440.0) > 0.1);
    assert!(power_at(&decoded.channels[1][mid], 660.0) > 0.1);
    assert!(!dir.path().join("out.mp3.part").exists());
}

#[test]
fn m4a_round_trip_keeps_duration_and_signal() {
    if !ffmpeg_available() {
        eprintln!("skip: ffmpeg not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.m4a");
    let pcm = test_pcm();
    write(&path, &pcm, Format::M4a).unwrap();

    let decoded = load_path(&path).unwrap();
    let tenth = SAMPLE_RATE as usize / 10;
    assert!(
        decoded.frames().abs_diff(pcm.frames()) <= tenth,
        "{} frames",
        decoded.frames()
    );
    let mid = decoded.frames() / 4..decoded.frames() * 3 / 4;
    assert!(power_at(&decoded.channels[0][mid.clone()], 440.0) > 0.1);
    assert!(power_at(&decoded.channels[1][mid], 660.0) > 0.1);
    assert!(!dir.path().join("out.m4a.part").exists());
}

#[test]
fn a_failed_ffmpeg_run_leaves_no_part_or_final_file() {
    if !ffmpeg_available() {
        eprintln!("skip: ffmpeg not on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut pcm = test_pcm();
    // The AAC encoder refuses NaN after ffmpeg has opened the output.
    pcm.channels[0].fill(f32::NAN);
    let err = write(&dir.path().join("out.m4a"), &pcm, Format::M4a).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Output, "{err}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn keep_middle_takes_the_centre_and_leaves_short_audio_whole() {
    let ramp = |len: u16| {
        let channel: Vec<f32> = (0..len).map(f32::from).collect();
        Pcm {
            channels: [channel.clone(), channel],
        }
    };
    let kept = |len: u16, frames: usize| {
        let mut pcm = ramp(len);
        pcm.keep_middle(frames);
        assert_eq!(pcm.channels[0], pcm.channels[1]);
        pcm.channels[0].clone()
    };
    assert_eq!(kept(3, 4), [0.0, 1.0, 2.0]);
    assert_eq!(kept(4, 4), [0.0, 1.0, 2.0, 3.0]);
    assert_eq!(kept(10, 4), [3.0, 4.0, 5.0, 6.0]);
    assert_eq!(kept(9, 4), [2.0, 3.0, 4.0, 5.0]);
}

#[test]
fn failed_write_leaves_no_part_or_final_file() {
    let dir = tempfile::tempdir().unwrap();
    let pcm = test_pcm();

    // The directory is missing: the .part cannot be created.
    let missing = dir.path().join("gone").join("out.wav");
    let err = write(&missing, &pcm, Format::Wav).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Output);

    // The final name is a directory: the encode succeeds, the rename fails, the .part must go.
    let mut formats = vec![Format::Wav, Format::Flac, Format::Mp3];
    if ffmpeg_available() {
        formats.push(Format::M4a);
    }
    for format in formats {
        let blocked = dir.path().join(format!("blocked.{}", format.extension()));
        std::fs::create_dir(&blocked).unwrap();
        let err = write(&blocked, &pcm, format).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Output);
        assert!(blocked.is_dir());
        assert!(
            !dir.path()
                .join(format!("blocked.{}.part", format.extension()))
                .exists()
        );
    }
}

#[test]
fn undecodable_input_is_an_input_error() {
    let err = load_bytes(b"this is not audio at all").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Input);
    let err = load_path(Path::new("does-not-exist.wav")).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Input);
}
