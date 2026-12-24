//! The separation pipeline through the public API: fake networks for the pipeline, OOM, cancel and progress rules,
//! the MDX-Net pipeline golden, and the committed tiny model on the CPU (needs `ORT_DYLIB_PATH`, which
//! `scripts/check.sh` sets).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sstem_core::audio::{Format, Pcm, load_path, write};
use sstem_core::{
    Cache, CancellationToken, ChunkParams, Device, DeviceRequest, EngineError, ErrorKind, Host,
    MdxChunk, Network, Options, Precision, RoformerChunk, Separator, SpecChunk, StemAudio, VrBand,
    VrChunk, VrLayout,
};
use sstem_dsp::{ChunkScheme, Chunker, Mdx, Roformer, Stft, hann_periodic};
use sstem_runtime::Registry;
use sstem_runtime::ort_lib::{self, OrtSet};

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

fn pcm_stems(stems: Vec<sstem_core::Stem>) -> Vec<Pcm> {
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

// --- VR Architecture ---

/// 251 frames, so 4 windows of 320 frames and 5 more in the shifted pass.
const VR_LEN: usize = 4_000;
const VR_HOP: usize = 16;

/// One band over the whole spectrum, v5: the network drops 128 frames on each side of a window.
fn vr_params() -> ChunkParams {
    vr_params_at(44_100)
}

fn vr_params_at(sr: u32) -> ChunkParams {
    ChunkParams::Vr(VrChunk {
        layout: VrLayout {
            name: "test".to_owned(),
            bins: 32,
            sr,
            pre_filter_start: 31,
            pre_filter_stop: 32,
            mid_side: false,
            mid_side_b2: false,
            bands: vec![VrBand {
                sr,
                hl: VR_HOP as u32,
                n_fft: 64,
                crop_start: 0,
                crop_stop: 32,
                hpf_start: None,
                hpf_stop: None,
                lpf_start: None,
                lpf_stop: None,
                convert_channels: None,
            }],
        },
        arch_size: 123_821,
        nout: None,
        nout_lstm: None,
        v5_1: false,
    })
}

/// Masks each value by `bias + scale * magnitude`, records batch sizes, out of memory above `limit` windows, cancels
/// `token` on call `cancel_on`.
#[derive(Default)]
struct VrFake {
    bias: f32,
    scale: f32,
    sizes: Arc<Mutex<Vec<usize>>>,
    limit: Option<usize>,
    cancel_on: Option<(usize, CancellationToken)>,
}

impl Network for VrFake {
    fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
        const DROPPED: usize = 128;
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
        assert!(batch.as_slice().iter().all(|x| (0.0..=1.0).contains(x)));
        let [items, channels, rows, window] = batch.shape();
        let mask = batch
            .as_slice()
            .chunks_exact(window)
            .flat_map(|row| &row[DROPPED..window - DROPPED])
            .map(|x| self.bias + self.scale * x)
            .collect();
        Ok(SpecChunk::from_vec([items, channels, rows, window - 2 * DROPPED], mask).unwrap())
    }
}

fn varied() -> VrFake {
    VrFake {
        bias: 0.3,
        scale: 0.5,
        ..VrFake::default()
    }
}

fn constant(mask: f32) -> VrFake {
    VrFake {
        bias: mask,
        ..VrFake::default()
    }
}

/// The stems of `input` with the network's stem named `primary`.
fn vr_stems(
    network: VrFake,
    primary: &str,
    batch: usize,
    options: &Options,
    input: &Pcm,
) -> Vec<Pcm> {
    let stems = [primary.to_owned(), "rest".to_owned()];
    let mut separator =
        Separator::with_network(Box::new(network), &vr_params(), &stems, batch, options).unwrap();
    pcm_stems(
        separator
            .separate_pcm(input, &mut |_| {}, &CancellationToken::new())
            .unwrap(),
    )
}

/// SNR of `got` against `input` times `gain`, away from the edges, where the last hop is missing.
fn scaled_snr_db(input: &Pcm, gain: f32, got: &Pcm) -> f64 {
    let middle = 200..VR_LEN - 200;
    let cut = |pcm: &Pcm, gain: f32| Pcm {
        channels: pcm
            .channels
            .each_ref()
            .map(|c| c[middle.clone()].iter().map(|x| x * gain).collect()),
    };
    snr_db(&cut(input, gain), &cut(got, 1.0))
}

#[test]
fn vr_constant_mask_scales_the_mix_by_the_aggression_of_the_stem() {
    let input = signal(VR_LEN);
    let with = |aggression| Options {
        aggression,
        ..Options::default()
    };
    // Every row lies below the split row, which takes a third of the exponent's change: 2 * aggression / 100 for an
    // accompaniment, 1 minus that for other stems.
    let default_accompaniment = 0.25f32.powf(1.0 + 0.1 / 3.0);
    let default_vocals = 0.25f32.powf(1.0 + 0.9 / 3.0);
    for (primary, aggression, gain) in [
        ("instrumental", Some(0), 0.25),
        ("vocals", Some(0), 0.25),
        ("instrumental", None, default_accompaniment),
        ("vocals", None, default_vocals),
        ("vocals", Some(5), default_vocals),
    ] {
        let stems = vr_stems(constant(0.25), primary, 2, &with(aggression), &input);
        for (stem, gain) in stems.iter().zip([gain, 1.0 - gain]) {
            let db = scaled_snr_db(&input, gain, stem);
            assert!(db >= 50.0, "{primary} {aggression:?}: {db:.1} dB");
        }
    }
}

#[test]
fn vr_batch_size_and_out_of_memory_do_not_change_the_output() {
    let input = signal(VR_LEN);
    for tta in [false, true] {
        let options = Options {
            tta,
            ..Options::default()
        };
        let want = vr_stems(varied(), "vocals", 1, &options, &input);
        assert_eq!(vr_stems(varied(), "vocals", 3, &options, &input), want);

        let sizes = Arc::new(Mutex::new(Vec::new()));
        let fake = VrFake {
            sizes: Arc::clone(&sizes),
            limit: Some(1),
            ..varied()
        };
        let mut separator =
            Separator::with_network(Box::new(fake), &vr_params(), &names(), 4, &options).unwrap();
        let stems = separator
            .separate_pcm(&input, &mut |_| {}, &CancellationToken::new())
            .unwrap();
        assert_eq!(pcm_stems(stems), want);
        assert_eq!(separator.batch(), 1, "later inputs keep the smaller batch");
        let windows = if tta { 4 + 5 } else { 4 };
        let mut expected = vec![4, 2];
        expected.resize(2 + windows, 1);
        assert_eq!(*sizes.lock().unwrap(), expected);
    }

    let fake = VrFake {
        limit: Some(0),
        ..varied()
    };
    let error = separator_of(fake, &Options::default())
        .separate_pcm(&input, &mut |_| {}, &CancellationToken::new())
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::OutOfMemory, "{error}");
}

fn separator_of(network: impl Network + 'static, options: &Options) -> Separator {
    Separator::with_network(Box::new(network), &vr_params(), &names(), 2, options).unwrap()
}

#[test]
fn vr_shifted_pass_lines_up_with_the_first() {
    // The mask depends on the frame alone, so both passes agree and their average changes nothing.
    let input = signal(VR_LEN);
    let tta = Options {
        tta: true,
        ..Options::default()
    };
    let plain = vr_stems(varied(), "vocals", 2, &Options::default(), &input);
    assert_eq!(vr_stems(varied(), "vocals", 2, &tta, &input), plain);
}

#[test]
fn vr_post_process_gives_long_passages_to_the_primary_stem() {
    let input = signal(VR_LEN);
    let options = Options {
        post_process: true,
        ..Options::default()
    };
    let stems = vr_stems(constant(0.5), "instrumental", 2, &options, &input);
    // The last 32 frames fade.
    let end = VR_LEN - 40 * VR_HOP;
    let cut = |pcm: &Pcm| Pcm {
        channels: pcm.channels.each_ref().map(|c| c[200..end].to_vec()),
    };
    let db = snr_db(&cut(&input), &cut(&stems[0]));
    assert!(db >= 50.0, "{db:.1} dB");
    assert!(peak(&cut(&stems[1])) < 1e-3);
}

#[test]
fn vr_stems_are_as_long_as_the_input_and_finite() {
    for window in [320, 512, 1024] {
        let options = Options {
            window: Some(window),
            ..Options::default()
        };
        // Shorter than a hop, shorter than an STFT window, not a multiple of the hop, and silence.
        let inputs = [
            signal(1),
            signal(50),
            signal(VR_LEN + 7),
            Pcm {
                channels: [vec![0.0; 1_000], vec![0.0; 1_000]],
            },
        ];
        for input in inputs {
            for stem in vr_stems(varied(), "vocals", 2, &options, &input) {
                assert_eq!(stem.frames(), input.frames());
                assert!(stem.channels.iter().flatten().all(|x| x.is_finite()));
                if peak(&input) == 0.0 {
                    assert_eq!(peak(&stem), 0.0);
                }
            }
        }
    }
}

#[test]
fn vr_models_at_other_rates_return_to_44100_hz_in_place() {
    let input = signal(VR_LEN);
    let options = Options {
        aggression: Some(0),
        ..Options::default()
    };
    for rate in [32_000, 33_075] {
        let network = Box::new(constant(0.25));
        let stems = Separator::with_network(network, &vr_params_at(rate), &names(), 2, &options)
            .unwrap()
            .separate_pcm(&input, &mut |_| {}, &CancellationToken::new())
            .unwrap();
        for (stem, gain) in pcm_stems(stems).iter().zip([0.25, 0.75]) {
            assert_eq!(stem.frames(), VR_LEN);
            let db = scaled_snr_db(&input, gain, stem);
            assert!(db >= 40.0, "{rate} Hz: {db:.1} dB");
        }
    }
}

#[test]
fn vr_loud_stems_are_scaled_down_to_the_ceiling() {
    let mut input = signal(VR_LEN);
    input.channels.iter_mut().flatten().for_each(|x| *x *= 1.9);
    assert!(peak(&input) > 0.9);
    let options = Options {
        aggression: Some(0),
        ..Options::default()
    };
    let stems = vr_stems(constant(1.0), "vocals", 2, &options, &input);
    assert!((peak(&stems[0]) - 0.9).abs() < 1e-6, "{}", peak(&stems[0]));
}

#[test]
fn vr_progress_covers_both_passes_and_cancel_stops_between_batches() {
    let input = signal(VR_LEN);
    let options = Options {
        tta: true,
        ..Options::default()
    };
    let mut seen = Vec::new();
    Separator::with_network(Box::new(varied()), &vr_params(), &names(), 1, &options)
        .unwrap()
        .separate_pcm(&input, &mut |p| seen.push(p), &CancellationToken::new())
        .unwrap();
    let expected: Vec<f64> = (1..=9).map(|done| f64::from(done) / 9.0).collect();
    assert_eq!(seen, expected);

    let token = CancellationToken::new();
    let sizes = Arc::new(Mutex::new(Vec::new()));
    let fake = VrFake {
        sizes: Arc::clone(&sizes),
        cancel_on: Some((2, token.clone())),
        ..varied()
    };
    let error = Separator::with_network(Box::new(fake), &vr_params(), &names(), 1, &options)
        .unwrap()
        .separate_pcm(&input, &mut |_| {}, &token)
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Cancelled, "{error}");
    assert_eq!(sizes.lock().unwrap().len(), 2, "no batch after the cancel");
}

#[test]
fn vr_options_are_rejected_on_other_models_and_outside_their_range() {
    let default = Options::default;
    let vr_only = [
        Options {
            window: Some(512),
            ..default()
        },
        Options {
            aggression: Some(0),
            ..default()
        },
        Options {
            tta: true,
            ..default()
        },
        Options {
            post_process: true,
            ..default()
        },
    ];
    let out_of_range = [
        Options {
            window: Some(321),
            ..default()
        },
        Options {
            aggression: Some(101),
            ..default()
        },
        Options {
            aggression: Some(-101),
            ..default()
        },
    ];
    let mdx_only = [
        Options {
            overlap: Some(0.5),
            ..default()
        },
        Options {
            denoise: true,
            ..default()
        },
    ];
    // As `Separator::load` checks them, before any download.
    let registry = Registry::embedded().unwrap();
    let check = |model: &str, options: &Options| options.check(registry.find(model).unwrap());
    const VR: &str = "6_HP-Karaoke-UVR";
    for options in &vr_only {
        check(VR, options).unwrap();
        for other in ["best", "fast"] {
            let error = check(other, options).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Input, "{options:?}: {error}");
            assert!(error.to_string().contains("VR models only"), "{error}");
        }
    }
    for options in out_of_range.iter().chain(&mdx_only) {
        let error = check(VR, options).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Input, "{options:?}: {error}");
    }
}

// --- no_normalize ---

/// [`signal`] scaled to a peak of `level`.
fn signal_at(level: f32, len: usize) -> Pcm {
    let mut pcm = signal(len);
    let gain = level / peak(&pcm);
    pcm.channels.iter_mut().flatten().for_each(|x| *x *= gain);
    pcm
}

fn chunk_stems(params: &ChunkParams, no_normalize: bool, input: &Pcm) -> Vec<Pcm> {
    let options = Options {
        no_normalize,
        ..Options::default()
    };
    let stems = Separator::with_network(Box::new(Fake::default()), params, &names(), 2, &options)
        .unwrap()
        .separate_pcm(input, &mut |_| {}, &CancellationToken::new())
        .unwrap();
    pcm_stems(stems)
}

/// The largest difference between `want` and the sum of `parts` over `range`.
fn worst_error(want: &Pcm, parts: &[&Pcm], range: std::ops::Range<usize>) -> f32 {
    let mut worst = 0.0f32;
    for (c, channel) in want.channels.iter().enumerate() {
        for i in range.clone() {
            let sum: f32 = parts.iter().map(|part| part.channels[c][i]).sum();
            worst = worst.max((sum - channel[i]).abs());
        }
    }
    worst
}

fn mdx_params_without_compensation() -> ChunkParams {
    let ChunkParams::Mdx(chunk) = mdx_params() else {
        unreachable!("mdx_params is MDX-Net");
    };
    ChunkParams::Mdx(MdxChunk {
        compensate: 1.0,
        ..chunk
    })
}

#[test]
fn no_normalize_stems_add_back_to_the_input_at_every_level() {
    for params in [roformer_params(), mdx_params_without_compensation()] {
        for level in [0.5, 1.0, 1.5] {
            let input = signal_at(level, LEN);
            let stems = chunk_stems(&params, true, &input);
            let error = worst_error(&input, &[&stems[0], &stems[1]], 0..LEN);
            assert!(error < 1e-4, "{params:?} at {level}: {error}");
        }
    }
}

#[test]
fn no_normalize_stems_follow_the_input_level() {
    // The fake network is linear, so twice the input is twice each stem.
    for params in [roformer_params(), mdx_params()] {
        let quiet = chunk_stems(&params, true, &signal_at(0.5, LEN));
        let loud = chunk_stems(&params, true, &signal_at(1.0, LEN));
        for (quiet, loud) in quiet.iter().zip(&loud) {
            let error = worst_error(loud, &[quiet, quiet], 0..LEN);
            assert!(error < 1e-4, "{params:?}: {error}");
        }
    }
    // Nothing is scaled at 0.5, so the Roformer stems are the default ones.
    let quiet = signal_at(0.5, LEN);
    assert_eq!(
        chunk_stems(&roformer_params(), true, &quiet),
        chunk_stems(&roformer_params(), false, &quiet)
    );
}

#[test]
fn default_stems_stay_under_the_ceiling() {
    for params in [roformer_params(), mdx_params_without_compensation()] {
        for stem in chunk_stems(&params, false, &signal_at(1.0, LEN)) {
            assert!(peak(&stem) <= 0.9 + 1e-6, "{params:?}: {}", peak(&stem));
        }
    }
}

#[test]
fn vr_no_normalize_stems_add_back_to_the_input() {
    let input = signal_at(1.0, VR_LEN);
    let with = |no_normalize| {
        let options = Options {
            aggression: Some(0),
            no_normalize,
            ..Options::default()
        };
        vr_stems(constant(0.95), "vocals", 2, &options, &input)
    };
    let middle = 200..VR_LEN - 200;
    let kept = with(true);
    let error = worst_error(&input, &[&kept[0], &kept[1]], middle.clone());
    assert!(error < 1e-4, "{error}");
    let default = with(false);
    assert!(peak(&default[0]) <= 0.9 + 1e-6);
    assert!(worst_error(&input, &[&default[0], &default[1]], middle) > 0.01);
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
