//! The separation pipeline through the public API: fake networks for the pipeline, OOM, cancel and progress rules,
//! the MDX-Net pipeline golden, and the committed tiny model on the CPU (needs `ORT_DYLIB_PATH`, which
//! `scripts/check.sh` sets).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use riff_stem_core::audio::{Format, Pcm, load_path, write};
use riff_stem_core::{
    Cache, CancellationToken, ChunkParams, Device, DeviceRequest, EngineError, ErrorKind, Host,
    MdxChunk, Network, Options, Precision, RoformerChunk, Separator, SpecChunk, StemAudio,
};
use riff_stem_dsp::{ChunkScheme, Chunker, Mdx, Roformer, Stft, hann_periodic};
use riff_stem_runtime::Registry;
use riff_stem_runtime::ort_lib::{self, OrtSet};

const LEN: usize = 700;
const TINY_SHA256: &str = "9dca8c8dc77d07c7e035d422172fceba175b9b9e4b750e571f255d27a8d68207";

fn roformer_params() -> ChunkParams {
    // Chunk 128 samples, step 32: 19 chunks for LEN.
    ChunkParams::Roformer(RoformerChunk {
        n_fft: 32,
        hop: 8,
        dim_t: 17,
        num_overlap: 4,
    })
}

/// The scaled MDX golden geometry (fixtures/golden/mdx/params.json).
fn mdx_params() -> ChunkParams {
    ChunkParams::Mdx(MdxChunk {
        n_fft: 256,
        hop: 64,
        dim_f: 96,
        dim_t: 32,
        overlap: 0.25,
        compensate: 1.021,
    })
}

fn sequential_scheme(params: &ChunkParams) -> ChunkScheme {
    match params {
        ChunkParams::Roformer(_) => {
            Roformer::new(Stft::new(32, 8, hann_periodic(32)).unwrap(), 17, 4)
                .unwrap()
                .into()
        }
        ChunkParams::Mdx(_) => Mdx::new(256, 64, 96, 32, 0.25).unwrap().into(),
        ChunkParams::Vr(_) => unreachable!("VR does not use the chunk loop"),
    }
}

fn names() -> Vec<String> {
    vec!["vocals".to_owned(), "instrumental".to_owned()]
}

fn signal(len: usize) -> Pcm {
    Pcm {
        channels: [
            (0..len).map(|i| (i as f32 * 0.13).sin() * 0.5).collect(),
            (0..len).map(|i| (i as f32 * 0.29).cos() * 0.4).collect(),
        ],
    }
}

/// Not the identity, so a chunk routed to the wrong place shows; gains at most 1 keep stems under the 0.9 ceiling.
fn gain(spec: &SpecChunk) -> SpecChunk {
    let mut out = spec.clone();
    for b in 0..out.batch() {
        for (i, x) in out.item_mut(b).iter_mut().enumerate() {
            *x *= 0.5 + 0.25 * ((i % 3) as f32);
        }
    }
    out
}

/// Runs [`gain`], records each call's batch size, out of memory above `limit` chunks, cancels `token` on call
/// `cancel_on`.
#[derive(Default)]
struct Fake {
    sizes: Arc<Mutex<Vec<usize>>>,
    limit: Option<usize>,
    cancel_on: Option<(usize, CancellationToken)>,
}

impl Network for Fake {
    fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
        let mut sizes = self.sizes.lock().unwrap();
        sizes.push(batch.batch());
        if let Some((call, token)) = &self.cancel_on
            && sizes.len() == *call
        {
            token.cancel();
        }
        if self.limit.is_some_and(|limit| batch.batch() > limit) {
            return Err(EngineError::OutOfMemory {
                message: "Failed to allocate memory".to_owned(),
            });
        }
        Ok(gain(batch))
    }
}

struct Broken;

impl Network for Broken {
    fn run(&mut self, _: &SpecChunk) -> Result<SpecChunk, EngineError> {
        Err(EngineError::OutputRank { got: 3 })
    }
}

fn separator(network: impl Network + 'static, params: &ChunkParams, batch: usize) -> Separator {
    Separator::with_network(
        Box::new(network),
        params,
        &names(),
        batch,
        &Options::default(),
    )
    .unwrap()
}

fn pcm_stems(stems: Vec<riff_stem_core::Stem>) -> Vec<Pcm> {
    stems
        .into_iter()
        .map(|s| match s.audio {
            StemAudio::Pcm(pcm) => pcm,
            StemAudio::File(path) => panic!("expected PCM, got {}", path.display()),
        })
        .collect()
}

fn peak(pcm: &Pcm) -> f32 {
    pcm.channels
        .iter()
        .flatten()
        .fold(0.0, |m, x| m.max(x.abs()))
}

/// Stems the pipeline must produce for [`signal`]: the sequential `Chunker::run` output and the residual.
/// The input and stems stay under 0.9, so no normalisation applies.
fn expected(params: &ChunkParams, input: &Pcm) -> [Pcm; 2] {
    let audio = [input.channels[0].as_slice(), input.channels[1].as_slice()];
    let out = Chunker::with_scheme(sequential_scheme(params), 1)
        .unwrap()
        .run(&audio, |spec| Ok(gain(spec)))
        .unwrap();
    let (scale, compensate) = match params {
        ChunkParams::Roformer(_) => (1.0, 1.0),
        ChunkParams::Mdx(p) => (peak(input), p.compensate as f32),
        ChunkParams::Vr(_) => unreachable!("VR does not use the chunk loop"),
    };
    let first = Pcm {
        channels: [0, 1].map(|c| out[c].iter().map(|x| x * scale).collect()),
    };
    let second = Pcm {
        channels: [0, 1].map(|c| {
            input.channels[c]
                .iter()
                .zip(&first.channels[c])
                .map(|(m, v)| m - v * compensate)
                .collect()
        }),
    };
    assert!(peak(&first) < 0.9 && peak(&second) < 0.9);
    [first, second]
}

#[test]
fn pipeline_matches_sequential_chunker_bit_for_bit() {
    let input = signal(LEN);
    for params in [roformer_params(), mdx_params()] {
        let want = expected(&params, &input);
        for batch in [1, 3] {
            let stems = separator(Fake::default(), &params, batch)
                .separate_pcm(&input, &mut |_| {}, &CancellationToken::new())
                .unwrap();
            assert_eq!(stems[0].name, "vocals");
            assert_eq!(stems[1].name, "instrumental");
            assert_eq!(pcm_stems(stems), want, "{params:?} batch {batch}");
        }
    }
}

#[test]
fn out_of_memory_halves_the_batch_and_keeps_the_output() {
    let input = signal(LEN);
    let params = roformer_params();
    let sizes = Arc::new(Mutex::new(Vec::new()));
    let fake = Fake {
        sizes: Arc::clone(&sizes),
        limit: Some(1),
        cancel_on: None,
    };
    let mut separator = separator(fake, &params, 4);
    let stems = separator
        .separate_pcm(&input, &mut |_| {}, &CancellationToken::new())
        .unwrap();
    assert_eq!(pcm_stems(stems), expected(&params, &input));
    let sizes = sizes.lock().unwrap();
    assert_eq!(sizes[..3], [4, 2, 1], "{sizes:?}");
    assert!(sizes[2..].iter().all(|&s| s == 1), "{sizes:?}");
    assert_eq!(sizes.len() - 2, 19, "every chunk ran once at size 1");
    assert_eq!(separator.batch(), 1, "later inputs keep the smaller batch");
}

#[test]
fn out_of_memory_at_batch_one_is_out_of_memory() {
    let fake = Fake {
        limit: Some(0),
        ..Fake::default()
    };
    let error = separator(fake, &roformer_params(), 2)
        .separate_pcm(&signal(LEN), &mut |_| {}, &CancellationToken::new())
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::OutOfMemory, "{error}");
}

#[test]
fn model_failure_is_reported() {
    let error = separator(Broken, &mdx_params(), 1)
        .separate_pcm(&signal(LEN), &mut |_| {}, &CancellationToken::new())
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Input, "{error}");
    assert!(error.to_string().contains("model"), "{error}");
}

#[test]
fn cancel_mid_run_is_cancelled_and_writes_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("song.wav");
    write(&input, &signal(LEN), Format::Wav).unwrap();
    let out = temp.path().join("out");
    let token = CancellationToken::new();
    let fake = Fake {
        cancel_on: Some((2, token.clone())),
        ..Fake::default()
    };
    let error = separator(fake, &roformer_params(), 1)
        .separate_file(&input, &out, &mut |_| {}, &token)
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Cancelled, "{error}");
    let left = fs::read_dir(&out).map_or(0, |entries| entries.count());
    assert_eq!(left, 0, "no output files after a cancel");
}

#[test]
fn progress_is_monotonic_and_ends_at_one() {
    for params in [roformer_params(), mdx_params()] {
        let mut seen = Vec::new();
        // Batch 1: the MDX plan has only two chunks.
        separator(Fake::default(), &params, 1)
            .separate_pcm(
                &signal(LEN),
                &mut |p| seen.push(p),
                &CancellationToken::new(),
            )
            .unwrap();
        assert!(seen.len() > 1, "{seen:?}");
        assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
        assert!(seen.iter().all(|p| (0.0..=1.0).contains(p)), "{seen:?}");
        assert_eq!(seen.last(), Some(&1.0));
    }
}

#[test]
fn stems_filter_keeps_only_named_stems_and_rejects_unknown_ones() {
    let options = Options {
        stems: Some(vec!["instrumental".to_owned()]),
        ..Options::default()
    };
    let mut separator = Separator::with_network(
        Box::new(Fake::default()),
        &roformer_params(),
        &names(),
        1,
        &options,
    )
    .unwrap();
    let stems = separator
        .separate_pcm(&signal(LEN), &mut |_| {}, &CancellationToken::new())
        .unwrap();
    assert_eq!(stems.len(), 1);
    assert_eq!(stems[0].name, "instrumental");

    let unknown = Options {
        stems: Some(vec!["drums".to_owned()]),
        ..Options::default()
    };
    let error = Separator::with_network(
        Box::new(Fake::default()),
        &roformer_params(),
        &names(),
        1,
        &unknown,
    )
    .err()
    .unwrap();
    assert_eq!(error.kind(), ErrorKind::Input, "{error}");
    assert!(error.to_string().contains("drums"), "{error}");

    // Through load: rejected before any download or library load.
    let temp = tempfile::tempdir().unwrap();
    let options = Options {
        model: "tiny".to_owned(),
        cache: Some(Cache::new(temp.path())),
        ..unknown
    };
    let error = Separator::load_on(&tiny_host(), &options, &mut |_| {})
        .err()
        .unwrap();
    assert_eq!(error.kind(), ErrorKind::Input, "{error}");
}

#[test]
fn mdx_options_are_rejected_on_other_models_and_outside_their_range() {
    let overlap = Options {
        overlap: Some(0.5),
        ..Options::default()
    };
    let denoise = Options {
        denoise: true,
        ..Options::default()
    };
    let out_of_range = [-0.1, 1.0, f64::NAN].map(|value| {
        let options = Options {
            overlap: Some(value),
            ..Options::default()
        };
        (mdx_params(), options)
    });
    let wrong_arch = [&overlap, &denoise].map(|o| (roformer_params(), o.clone()));
    for (params, options) in wrong_arch.into_iter().chain(out_of_range) {
        let error =
            Separator::with_network(Box::new(Fake::default()), &params, &names(), 1, &options)
                .err()
                .unwrap();
        assert_eq!(error.kind(), ErrorKind::Input, "{options:?}: {error}");
    }

    // Through load: rejected before any download or library load.
    for options in [overlap, denoise] {
        let temp = tempfile::tempdir().unwrap();
        let options = Options {
            model: "tiny".to_owned(),
            cache: Some(Cache::new(temp.path())),
            ..options
        };
        let error = Separator::load_on(&tiny_host(), &options, &mut |_| {})
            .err()
            .unwrap();
        assert_eq!(error.kind(), ErrorKind::Input, "{error}");
        assert!(error.to_string().contains("MDX-Net"), "{error}");
    }
}

// --- MDX-Net pipeline golden (D6: peak normalisation, compensate, second stem) ---

fn read_f32(name: &str, len: usize) -> Vec<f32> {
    let path = repo().join("fixtures/golden/mdx").join(name);
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(bytes.len(), len * 4, "{}", path.display());
    let (words, _) = bytes.as_chunks::<4>();
    words.iter().map(|&b| f32::from_le_bytes(b)).collect()
}

fn planar(name: &str) -> Pcm {
    let data = read_f32(name, 2 * LEN);
    Pcm {
        channels: [data[..LEN].to_vec(), data[LEN..].to_vec()],
    }
}

fn snr_db(reference: &Pcm, output: &Pcm) -> f64 {
    let (mut signal, mut noise) = (0.0f64, 0.0f64);
    for (r, o) in reference.channels.iter().zip(&output.channels) {
        assert_eq!(r.len(), o.len());
        for (&r, &o) in r.iter().zip(o) {
            let (r, o) = (f64::from(r), f64::from(o));
            signal += r * r;
            noise += (r - o) * (r - o);
        }
    }
    10.0 * (signal / noise.max(1e-300)).log10()
}

/// The golden recorder's gain on the MDX layout: plane = channel * 2 + part, gain row = bin * 2 + channel.
struct MdxGain;

impl Network for MdxGain {
    fn run(&mut self, spec: &SpecChunk) -> Result<SpecChunk, EngineError> {
        let mut out = spec.clone();
        let [batch, planes, dim_f, frames] = out.shape();
        for b in 0..batch {
            let item = out.item_mut(b);
            for plane in 0..planes {
                for bin in 0..dim_f {
                    let f = bin * 2 + plane / 2;
                    for t in 0..frames {
                        let g = (0.5 + 0.4 * (0.37 * f as f64 + 0.11 * t as f64).sin()) as f32;
                        item[(plane * dim_f + bin) * frames + t] *= g;
                    }
                }
            }
        }
        Ok(out)
    }
}

#[test]
fn mdx_pipeline_matches_the_golden() {
    let input = planar("pipeline_in.f32");
    assert!(peak(&input) > 0.9, "the golden input is loud on purpose");
    let stems = separator(MdxGain, &mdx_params(), 2)
        .separate_pcm(&input, &mut |_| {}, &CancellationToken::new())
        .unwrap();
    for (stem, file) in pcm_stems(stems)
        .iter()
        .zip(["pipeline_vocals.f32", "pipeline_instrumental.f32"])
    {
        let db = snr_db(&planar(file), stem);
        println!("{file}: SNR {db:.1} dB");
        assert!(db >= 90.0, "{file}: SNR {db:.1} dB < 90 dB");
    }
}

// --- tiny.onnx on the CPU ---

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tiny_model() -> PathBuf {
    repo().join("fixtures/onnx/tiny.onnx")
}

/// A registry whose only model is `tiny` (fp32, stems `a` and `b`); its file is planted, never fetched.
fn tiny_host() -> Host {
    let size = fs::metadata(tiny_model()).unwrap().len();
    let registry = Registry::parse(&format!(
        r#"
[[model]]
id = "tiny"
preset = "tiny-preset"
arch = "mel-band-roformer"
stems = ["a", "b"]
licence = "MIT"
source = "fixtures/onnx/tiny.onnx"
status = "runtime-tested"

[model.chunk]
n_fft = 256
hop = 64
dim_t = 129
num_overlap = 2

[model.files.fp32]
file = "tiny.fp32.onnx"
url = "http://127.0.0.1:9/tiny.onnx"
size = {size}
sha256 = "{TINY_SHA256}"
vram_per_chunk_mib = 100
"#
    ))
    .unwrap();
    Host {
        registry,
        gpu: Err("no GPU in tests".to_owned()),
    }
}

/// Plants the tiny model and the base ONNX Runtime set from `ORT_DYLIB_PATH`; `false` (with a note) without it.
fn plant(cache: &Cache) -> bool {
    let Some(dylib) = std::env::var_os("ORT_DYLIB_PATH").map(PathBuf::from) else {
        println!("skipped: ORT_DYLIB_PATH not set; run bash scripts/check.sh");
        return false;
    };
    let models = cache.models().join("tiny");
    fs::create_dir_all(&models).unwrap();
    fs::copy(tiny_model(), models.join("tiny.fp32.onnx")).unwrap();
    let target = ort_lib::dir(cache, OrtSet::Base);
    fs::create_dir_all(&target).unwrap();
    for entry in fs::read_dir(dylib.parent().unwrap()).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            fs::copy(&path, target.join(path.file_name().unwrap())).unwrap();
        }
    }
    true
}

#[test]
fn tiny_model_on_cpu_writes_both_stems_for_long_and_short_input() {
    let temp = tempfile::tempdir().unwrap();
    let cache = Cache::new(temp.path().join("cache"));
    if !plant(&cache) {
        return;
    }
    let options = Options {
        // The preset name resolves to the model.
        model: "tiny-preset".to_owned(),
        device: DeviceRequest::Forced(Device::Cpu),
        precision: Some(Precision::Fp32),
        cache: Some(cache),
        ..Options::default()
    };
    let mut separator = Separator::load_on(&tiny_host(), &options, &mut |_| {}).unwrap();
    let out = temp.path().join("out");
    // 20,000 samples span several 8,192-sample chunks; 1,000 is shorter than one and gets padded.
    for (name, len) in [("song", 20_000), ("short", 1_000)] {
        let input = temp.path().join(format!("{name}.wav"));
        write(&input, &signal(len), Format::Wav).unwrap();
        let stems = separator
            .separate_file(&input, &out, &mut |_| {}, &CancellationToken::new())
            .unwrap();
        assert_eq!(stems.len(), 2);
        for (stem, expected) in stems.iter().zip(["a", "b"]) {
            let path = out.join(format!("{name}.{expected}.wav"));
            assert_eq!(stem.name, expected);
            assert_eq!(stem.audio, StemAudio::File(path.clone()));
            let pcm = load_path(&path).unwrap();
            assert_eq!(pcm.frames(), len, "{}", path.display());
            assert!(pcm.channels.iter().flatten().all(|x| x.is_finite()));
        }
    }
    let leftovers: Vec<_> = fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|n| n.to_string_lossy().ends_with(".part"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}
