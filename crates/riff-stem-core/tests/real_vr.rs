//! VR Architecture parity with audio-separator on the CPU. The tests are ignored: they need the checkpoints and references
//! in `$RIFF_STEM_SCRATCH` (default `<repo>/scratch`, see `tools/reference/record_vr.py`) and skip with a note without
//! them. They never touch the GPU, unlike `real_models.rs`, whose setup loads the CUDA libraries first. Run:
//! `cargo test --release -p riff-stem-core --test real_vr -- --ignored --nocapture`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use riff_stem_core::audio::{Pcm, load_path};
use riff_stem_core::{
    Cache, CancellationToken, Device, DeviceRequest, Host, Options, Precision, Separator,
};
use riff_stem_runtime::models;

const KARAOKE: &str = "6_HP-Karaoke-UVR";
const DENOISE: &str = "UVR-DeNoise-Lite";
const BAR_DB: f64 = 40.0;

/// One model at a time: each run takes gigabytes.
static SERIAL: Mutex<()> = Mutex::new(());

fn scratch_dir() -> PathBuf {
    std::env::var_os("RIFF_STEM_SCRATCH").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scratch"),
        PathBuf::from,
    )
}

/// Links the checkpoint into the cache unless the model is converted already, so nothing downloads. Loading verifies
/// its sha256 and converts it.
fn plant(cache: &Cache, host: &Host, scratch: &Path, id: &str) {
    if models::path(cache, &host.registry, id, Precision::Fp32).is_some() {
        return;
    }
    let file = &host.registry.get(id).unwrap().files[&Precision::Fp32].file;
    let target = cache.models().join(id).join(file);
    if target.is_file() {
        return;
    }
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    let source = scratch.join("models/uvr").join(file);
    if fs::hard_link(&source, &target).is_err() {
        fs::copy(&source, &target).unwrap();
    }
}

fn snr_db(reference: &Pcm, output: &Pcm) -> f64 {
    assert_eq!(reference.frames(), output.frames(), "stem lengths differ");
    let (mut signal, mut noise) = (0.0f64, 0.0f64);
    for (r, o) in reference.channels.iter().zip(&output.channels) {
        for (&r, &o) in r.iter().zip(o) {
            let (r, o) = (f64::from(r), f64::from(o));
            signal += r * r;
            noise += (r - o) * (r - o);
        }
    }
    10.0 * (signal / noise.max(1e-300)).log10()
}

/// Separates the eval clip as a file and compares both stems with `ref/<reference>/`, whose files carry the stem names
/// `labels`, the model's own stem first.
fn check_parity(id: &str, labels: [&str; 2], reference: &str, options: Options) {
    let _exclusive = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let scratch = scratch_dir();
    let mix = scratch.join("eval/mix.wav");
    let folder = scratch.join("ref").join(reference);
    let host = Host::detect().unwrap();
    let model = host.registry.get(id).unwrap();
    let checkpoint = scratch
        .join("models/uvr")
        .join(&model.files[&Precision::Fp32].file);
    let needed = [mix.clone(), folder.join("quick.json"), checkpoint];
    if let Some(missing) = needed.iter().find(|path| !path.is_file()) {
        println!(
            "skipped: missing {}; record it with tools/reference/record_vr.py",
            missing.display()
        );
        return;
    }
    let cache = Cache::new(scratch.join("cache"));
    plant(&cache, &host, &scratch, id);

    let options = Options {
        model: id.to_owned(),
        device: DeviceRequest::Forced(Device::Cpu),
        cache: Some(cache),
        ..options
    };
    let mut separator = Separator::load_on(&host, &options, &mut |_| {}).unwrap();
    let out = tempfile::tempdir().unwrap();
    let running = Instant::now();
    separator
        .separate_file(&mix, out.path(), &mut |_| {}, &CancellationToken::new())
        .unwrap();
    println!("{reference}: separate_file {:.2?}", running.elapsed());

    let mut failed = Vec::new();
    for (stem, label) in model.stems.iter().zip(labels) {
        let got = load_path(&out.path().join(format!("mix.{stem}.wav"))).unwrap();
        let want = folder
            .join("file-pipeline")
            .join(format!("mix_({label})_{id}.wav"));
        let mut want = load_path(&want).unwrap();
        // The reference drops the last partial hop, or adds a sample when it resamples; core keeps the input's length.
        let missing = got.frames().abs_diff(want.frames());
        assert!(missing < 1024, "{stem}: lengths differ by {missing}");
        for channel in &mut want.channels {
            channel.resize(got.frames(), 0.0);
        }
        let db = snr_db(&want, &got);
        println!("{reference}: {stem} SNR {db:.2} dB (bar {BAR_DB} dB)");
        if db < BAR_DB {
            failed.push(format!("{stem} {db:.2} dB"));
        }
    }
    assert!(
        failed.is_empty(),
        "{reference} below {BAR_DB} dB: {failed:?}"
    );
}

fn check_karaoke(reference: &str, options: Options) {
    check_parity(KARAOKE, ["Instrumental", "Vocals"], reference, options);
}

#[test]
#[ignore = "needs the checkpoint and reference in the shared scratch"]
fn karaoke_matches_the_audio_separator_reference() {
    check_karaoke("uvr-6_HP-Karaoke-UVR", Options::default());
}

#[test]
#[ignore = "needs the checkpoint and reference in the shared scratch"]
fn denoise_lite_matches_the_audio_separator_reference() {
    check_parity(
        DENOISE,
        ["Noise", "No Noise"],
        "uvr-UVR-DeNoise-Lite",
        Options::default(),
    );
}

/// A v4 model at 33075 Hz, so its stems are resampled back.
#[test]
#[ignore = "needs the checkpoint and reference in the shared scratch"]
fn mgm_lowend_b_matches_the_audio_separator_reference() {
    check_parity(
        "MGM_LOWEND_B_v4",
        ["Instrumental", "Vocals"],
        "uvr-MGM_LOWEND_B_v4",
        Options::default(),
    );
}

#[test]
#[ignore = "needs the checkpoint and reference in the shared scratch"]
fn karaoke_with_tta_matches_the_audio_separator_reference() {
    let options = Options {
        tta: true,
        ..Options::default()
    };
    check_karaoke("uvr-6_HP-Karaoke-UVR-tta", options);
}

#[test]
#[ignore = "needs the checkpoint and reference in the shared scratch"]
fn karaoke_with_post_process_matches_the_audio_separator_reference() {
    let options = Options {
        post_process: true,
        ..Options::default()
    };
    check_karaoke("uvr-6_HP-Karaoke-UVR-post-process", options);
}

#[test]
#[ignore = "needs the checkpoint and reference in the shared scratch"]
fn karaoke_with_window_512_matches_the_audio_separator_reference() {
    let options = Options {
        window: Some(512),
        ..Options::default()
    };
    check_karaoke("uvr-6_HP-Karaoke-UVR-window-512", options);
}

#[test]
#[ignore = "needs the checkpoint and reference in the shared scratch"]
fn karaoke_with_aggression_0_matches_the_audio_separator_reference() {
    let options = Options {
        aggression: Some(0),
        ..Options::default()
    };
    check_karaoke("uvr-6_HP-Karaoke-UVR-aggression-0", options);
}
