//! Golden tests against `tools/reference/goldens.py` (D8): raw little-endian f32 files.
//! The scaled set is committed; the model-size set lives in `scratch/golden/` and is skipped when absent.

use std::path::{Path, PathBuf};

use riff_stem_dsp::{CHANNELS, Chunker, SpecChunk, Stft, hann_periodic};

const MIN_SNR_DB: f64 = 90.0;

/// Mirrors `GoldenSet` in goldens.py; file sizes are checked against these shapes.
struct GoldenSet {
    name: &'static str,
    dir: &'static str,
    n_fft: usize,
    hop: usize,
    dim_t: usize,
    signal_len: usize,
    stft_len: usize,
}

const SCALED: GoldenSet = GoldenSet {
    name: "scaled",
    dir: "fixtures/golden/dsp",
    n_fft: 256,
    hop: 64,
    dim_t: 129,
    signal_len: 10600,
    stft_len: 512,
};

const MODEL: GoldenSet = GoldenSet {
    name: "model",
    dir: "scratch/golden",
    n_fft: 2048,
    hop: 441,
    dim_t: 1101,
    signal_len: 882000,
    stft_len: 22050,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_f32(dir: &Path, file: &str, len: usize) -> Vec<f32> {
    let path = dir.join(file);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(
        bytes.len(),
        len * 4,
        "{} has an unexpected size",
        path.display()
    );
    let (words, _) = bytes.as_chunks::<4>();
    words.iter().map(|&b| f32::from_le_bytes(b)).collect()
}

fn snr_db(reference: &[f32], output: &[f32]) -> f64 {
    assert_eq!(reference.len(), output.len());
    let (signal, noise) =
        reference
            .iter()
            .zip(output)
            .fold((0.0f64, 0.0f64), |(s, n), (&r, &o)| {
                let (r, o) = (f64::from(r), f64::from(o));
                (s + r * r, n + (r - o) * (r - o))
            });
    if noise == 0.0 {
        return f64::INFINITY;
    }
    10.0 * (signal / noise).log10()
}

fn check(set: &GoldenSet, what: &str, reference: &[f32], output: &[f32]) {
    let db = snr_db(reference, output);
    println!("{} {what}: SNR {db:.1} dB", set.name);
    assert!(
        db >= MIN_SNR_DB,
        "{} {what}: SNR {db:.1} dB < {MIN_SNR_DB} dB",
        set.name
    );
}

/// g(f, t) = 0.5 + 0.4 sin(0.37 f + 0.11 t), f = layout row, t = frame inside the chunk; on re and im.
fn apply_gain(item: &mut [f32], rows: usize, frames: usize) {
    for f in 0..rows {
        for t in 0..frames {
            let g = (0.5 + 0.4 * (0.37 * f as f64 + 0.11 * t as f64).sin()) as f32;
            let at = (f * frames + t) * 2;
            item[at] *= g;
            item[at + 1] *= g;
        }
    }
}

fn gain_network(spec: &SpecChunk) -> riff_stem_dsp::Result<SpecChunk> {
    let mut out = spec.clone();
    for b in 0..out.batch() {
        let (rows, frames) = (out.rows(), out.frames());
        apply_gain(out.item_mut(b), rows, frames);
    }
    Ok(out)
}

fn new_stft(set: &GoldenSet) -> Stft {
    Stft::new(set.n_fft, set.hop, hann_periodic(set.n_fft)).unwrap()
}

fn planar(interleaved_rows: &[f32], len: usize) -> Vec<&[f32]> {
    interleaved_rows.chunks_exact(len).collect()
}

fn run_set(set: &GoldenSet) {
    let dir = repo_root().join(set.dir);
    let signal = read_f32(&dir, "signal.f32", CHANNELS * set.signal_len);
    let channels = planar(&signal, set.signal_len);
    let head: Vec<&[f32]> = channels.iter().map(|c| &c[..set.stft_len]).collect();

    let mut stft = new_stft(set);
    let frames = stft.frames(set.stft_len);
    let rows = stft.freq_bins() * CHANNELS;
    let mut spec = vec![0.0; rows * frames * 2];
    stft.forward(&head, &mut spec).unwrap();
    check(
        set,
        "stft forward",
        &read_f32(&dir, "stft_model_layout.f32", spec.len()),
        &spec,
    );

    let mut waves = vec![Vec::new(); CHANNELS];
    stft.inverse(&spec, frames, &mut waves).unwrap();
    let out_len = waves[0].len();
    check(set, "stft round trip", &head.concat()[..], &waves.concat());
    assert_eq!(out_len, set.stft_len);

    apply_gain(&mut spec, rows, frames);
    stft.inverse(&spec, frames, &mut waves).unwrap();
    check(
        set,
        "istft gained",
        &read_f32(&dir, "istft_gained.f32", CHANNELS * out_len),
        &waves.concat(),
    );

    for overlap in [1, 4] {
        let mut chunker = Chunker::new(new_stft(set), set.dim_t, overlap, 2).unwrap();
        let out = chunker.run(&channels, gain_network).unwrap();
        let golden = read_f32(
            &dir,
            &format!("chunked_overlap{overlap}.f32"),
            CHANNELS * set.signal_len,
        );
        check(
            set,
            &format!("chunked overlap {overlap}"),
            &golden,
            &out.concat(),
        );
    }
}

#[test]
fn scaled_goldens() {
    run_set(&SCALED);
}

#[test]
fn model_size_goldens() {
    let dir = repo_root().join(MODEL.dir);
    if !dir.join("signal.f32").exists() {
        println!(
            "skip: {} absent; run tools/reference/goldens.py",
            dir.display()
        );
        return;
    }
    run_set(&MODEL);
}
