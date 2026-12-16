//! Golden tests against `tools/reference/goldens.py` (D8): raw little-endian f32 files.
//! The scaled set is committed; the model-size set lives in `scratch/golden/` and is skipped when absent.

use std::path::{Path, PathBuf};

use riff_stem_dsp::{
    CHANNELS, ChunkScheme, Chunker, MDX_PLANES, Mdx, SpecChunk, Stft, hann_periodic,
};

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
    let [batch, rows, frames, _] = out.shape();
    for b in 0..batch {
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
        let chunker = Chunker::new(new_stft(set), set.dim_t, overlap, 2).unwrap();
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

/// Mirrors `MdxSet` in goldens_mdx.py.
struct MdxSet {
    name: &'static str,
    n_fft: usize,
    hop: usize,
    dim_f: usize,
    dim_t: usize,
    signal_len: usize,
    short_len: usize,
}

const MDX_SCALED: MdxSet = MdxSet {
    name: "mdx scaled",
    n_fft: 256,
    hop: 64,
    dim_f: 96,
    dim_t: 32,
    signal_len: 4400,
    short_len: 700,
};

const MDX_MODEL: MdxSet = MdxSet {
    name: "mdx model",
    n_fft: 7680,
    hop: 1024,
    dim_f: 3072,
    dim_t: 256,
    signal_len: 700000,
    short_len: 20000,
};

/// The Roformer gain on the MDX layout: plane = channel * 2 + part, gain row = bin * 2 + channel.
fn mdx_gain_network(spec: &SpecChunk) -> riff_stem_dsp::Result<SpecChunk> {
    let mut out = spec.clone();
    let [batch, planes, dim_f, frames] = out.shape();
    for b in 0..batch {
        let item = out.item_mut(b);
        for plane in 0..planes {
            let channel = plane / 2;
            for bin in 0..dim_f {
                let f = bin * 2 + channel;
                for t in 0..frames {
                    let g = (0.5 + 0.4 * (0.37 * f as f64 + 0.11 * t as f64).sin()) as f32;
                    item[(plane * dim_f + bin) * frames + t] *= g;
                }
            }
        }
    }
    Ok(out)
}

fn mdx(set: &MdxSet, overlap: f64) -> ChunkScheme {
    Mdx::new(set.n_fft, set.hop, set.dim_f, set.dim_t, overlap)
        .unwrap()
        .into()
}

fn run_mdx_set(set: &MdxSet, dir: &Path) {
    let check = |what: &str, reference: &[f32], output: &[f32]| {
        let db = snr_db(reference, output);
        println!("{} {what}: SNR {db:.1} dB", set.name);
        assert!(
            db >= MIN_SNR_DB,
            "{} {what}: SNR {db:.1} dB < {MIN_SNR_DB} dB",
            set.name
        );
    };
    let signal = read_f32(dir, "signal.f32", CHANNELS * set.signal_len);
    let channels = planar(&signal, set.signal_len);
    let chunk_size = set.hop * (set.dim_t - 1);
    let trim = set.n_fft / 2;

    // Unweighted scheme with the signal shifted so chunk 1 holds exactly its first chunk_size samples and nothing
    // else touches that span: chunk 1's spectrogram is the STFT golden and its output the iSTFT golden.
    let lead = chunk_size - trim;
    let shifted: Vec<Vec<f32>> = channels
        .iter()
        .map(|c| {
            std::iter::repeat_n(0.0, lead)
                .chain(c.iter().copied())
                .collect()
        })
        .collect();
    let shifted: Vec<&[f32]> = shifted.iter().map(Vec::as_slice).collect();
    let plan = mdx(set, 0.0).plan(shifted[0].len());
    let spec = plan.analyser().analyse(&shifted, 1..2).unwrap();
    let mut stft_golden = read_f32(
        dir,
        "stft_mdx_layout.f32",
        MDX_PLANES * set.dim_f * set.dim_t,
    );
    // The golden is the plain STFT; the scheme zeroes bins 0..3 before the model.
    for plane in stft_golden.chunks_exact_mut(set.dim_f * set.dim_t) {
        plane[..3 * set.dim_t].fill(0.0);
    }
    check("stft forward", &stft_golden, spec.as_slice());

    let mut synthesiser = plan.synthesiser();
    let count = plan.chunk_count();
    let mut analyser = plan.analyser();
    for chunk in 0..count {
        let spec = analyser.analyse(&shifted, chunk..chunk + 1).unwrap();
        synthesiser
            .add(chunk..chunk + 1, &mdx_gain_network(&spec).unwrap())
            .unwrap();
    }
    let out = synthesiser.finish();
    let chunk1: Vec<f32> = out
        .iter()
        .flat_map(|c| c[lead..lead + chunk_size].iter().copied())
        .collect();
    check(
        "istft gained",
        &read_f32(dir, "istft_gained.f32", CHANNELS * chunk_size),
        &chunk1,
    );

    for (overlap, file) in [
        (0.25, "chunked_overlap_025.f32"),
        (0.5, "chunked_overlap_050.f32"),
    ] {
        let out = Chunker::with_scheme(mdx(set, overlap), 2)
            .unwrap()
            .run(&channels, mdx_gain_network)
            .unwrap();
        check(
            &format!("chunked overlap {overlap}"),
            &read_f32(dir, file, CHANNELS * set.signal_len),
            &out.concat(),
        );
    }

    let short = read_f32(dir, "short_signal.f32", CHANNELS * set.short_len);
    let out = Chunker::with_scheme(mdx(set, 0.25), 1)
        .unwrap()
        .run(&planar(&short, set.short_len), mdx_gain_network)
        .unwrap();
    check(
        "short chunked overlap 0.25",
        &read_f32(
            dir,
            "short_chunked_overlap_025.f32",
            CHANNELS * set.short_len,
        ),
        &out.concat(),
    );
}

#[test]
fn mdx_scaled_goldens() {
    run_mdx_set(&MDX_SCALED, &repo_root().join("fixtures/golden/mdx"));
}

#[test]
fn mdx_model_size_goldens() {
    let scratch = std::env::var_os("RIFF_STEM_SCRATCH")
        .map_or_else(|| repo_root().join("scratch"), PathBuf::from);
    let dir = scratch.join("golden/mdx");
    if !dir.join("signal.f32").exists() {
        println!(
            "skip: {} absent; run tools/reference/goldens_mdx.py",
            dir.display()
        );
        return;
    }
    run_mdx_set(&MDX_MODEL, &dir);
}
