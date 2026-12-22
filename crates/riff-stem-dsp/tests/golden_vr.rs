//! Golden tests of the VR band DSP and mask steps against `tools/reference/goldens_vr.py`: raw little-endian f32 files,
//! thinned to every n-th value.

use std::path::Path;

use realfft::num_complex::Complex32;
use riff_stem_dsp::vr::{
    Band, ChannelMix, Fade, Layout, Mask, Spectrogram, StereoWave, VrBands, WindowPlan,
};

const MIN_SNR_DB: f64 = 90.0;
const SAMPLE_RATE: u32 = 44_100;
const WAVE_STRIDE: usize = 13;
const SPEC_STRIDE: usize = 97;
const MASK_STRIDE: usize = 7;

fn read_f32(name: &str) -> Vec<f32> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/golden/vr")
        .join(format!("{name}.f32"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let (words, rest) = bytes.as_chunks::<4>();
    assert!(rest.is_empty(), "{name} is cut short");
    words.iter().map(|&b| f32::from_le_bytes(b)).collect()
}

fn check(name: &str, stride: usize, output: impl IntoIterator<Item = f32>) {
    let reference = read_f32(name);
    let output: Vec<f32> = output.into_iter().step_by(stride).collect();
    assert_eq!(reference.len(), output.len(), "{name}: length");
    let (signal, noise) = reference
        .iter()
        .zip(&output)
        .fold((0.0, 0.0), |(s, n), (&r, &o)| {
            let (r, o) = (f64::from(r), f64::from(o));
            (s + r * r, n + (r - o) * (r - o))
        });
    let db = 10.0 * (signal / noise).log10();
    println!("{name}: SNR {db:.1} dB");
    assert!(db >= MIN_SNR_DB, "{name}: SNR {db:.1} dB < {MIN_SNR_DB} dB");
}

fn check_wave(name: &str, wave: &StereoWave) {
    check(name, WAVE_STRIDE, wave.iter().flatten().copied());
}

/// `bias + scale * sin(0.37 row + 0.11 frame + channel)`, `[channel, row, frame]`.
fn grid(rows: usize, frames: usize, bias: f64, scale: f64) -> Vec<f32> {
    let mut values = Vec::with_capacity(2 * rows * frames);
    for channel in 0..2 {
        for row in 0..rows {
            for frame in 0..frames {
                let phase = 0.37 * row as f64 + 0.11 * frame as f64 + channel as f64;
                values.push((bias + scale * phase.sin()) as f32);
            }
        }
    }
    values
}

fn mask(rows: usize, frames: usize, values: &[f32]) -> Mask {
    let mut mask = Mask::zeros(rows, frames);
    mask.values_mut().copy_from_slice(values);
    mask
}

fn band(sr: u32, hop: usize, n_fft: usize, crop: [usize; 2]) -> Band {
    Band {
        sr,
        hop,
        n_fft,
        crop_start: crop[0],
        crop_stop: crop[1],
        highpass: None,
        lowpass: None,
        stereo_n: false,
    }
}

fn fade([start, stop]: [usize; 2]) -> Option<Fade> {
    Some(Fade { start, stop })
}

fn low(band: Band, lowpass: [usize; 2]) -> Band {
    Band {
        lowpass: fade(lowpass),
        ..band
    }
}

fn high(band: Band, highpass: [usize; 2]) -> Band {
    Band {
        highpass: fade(highpass),
        ..band
    }
}

fn layout(bins: usize, pre_filter: [usize; 2], bands: Vec<Band>) -> Layout {
    Layout {
        bins,
        sr: bands[bands.len() - 1].sr,
        pre_filter: fade(pre_filter),
        channel_mix: ChannelMix::LeftRight,
        v5_1: false,
        bands,
    }
}

fn one_band() -> Layout {
    layout(1024, [1000, 1021], vec![band(33_075, 384, 2048, [0, 1024])])
}

fn two_bands() -> Layout {
    let bands = vec![
        low(band(6_000, 66, 512, [0, 240]), [60, 118]),
        high(band(32_000, 352, 1024, [22, 505]), [44, 23]),
    ];
    layout(768, [710, 731], bands)
}

fn three_bands_mid_side() -> Layout {
    let bands = vec![
        low(band(11_025, 128, 768, [0, 278]), [28, 140]),
        high(low(band(22_050, 256, 768, [14, 322]), [283, 314]), [70, 14]),
        high(band(44_100, 512, 768, [131, 313]), [154, 141]),
    ];
    Layout {
        channel_mix: ChannelMix::MidSide,
        ..layout(768, [757, 768], bands)
    }
}

fn three_bands_mid_side_b2() -> Layout {
    let bands = vec![
        low(band(11_025, 108, 1024, [0, 187]), [92, 186]),
        high(low(band(22_050, 216, 768, [0, 212]), [174, 209]), [68, 34]),
        high(band(44_100, 432, 640, [66, 307]), [86, 72]),
    ];
    Layout {
        channel_mix: ChannelMix::MidSideB2,
        ..layout(640, [639, 640], bands)
    }
}

fn four_bands() -> Layout {
    let bands = vec![
        low(band(11_025, 128, 1024, [0, 186]), [37, 73]),
        high(low(band(11_025, 128, 512, [4, 185]), [93, 185]), [36, 18]),
        high(low(band(22_050, 256, 512, [46, 186]), [164, 186]), [93, 46]),
        high(band(44_100, 512, 768, [121, 382]), [138, 123]),
    ];
    layout(768, [740, 768], bands)
}

fn four_bands_v5_1(stereo_n: bool) -> Layout {
    let top = high(band(44_100, 480, 960, [78, 383]), [130, 86]);
    let bands = vec![
        low(band(7_350, 80, 640, [0, 85]), [25, 53]),
        high(low(band(7_350, 80, 320, [4, 87]), [31, 62]), [25, 12]),
        high(low(band(14_700, 160, 512, [17, 216]), [139, 210]), [48, 24]),
        Band { stereo_n, ..top },
    ];
    Layout {
        v5_1: true,
        ..layout(672, [668, 672], bands)
    }
}

fn check_layout(name: &str, layout: Layout) {
    let signal = read_f32("signal");
    let (left, right) = signal.split_at(signal.len() / 2);
    let signal = [left.to_vec(), right.to_vec()];

    let bands = VrBands::new(layout).unwrap();
    let waves = bands.band_waves(&signal, SAMPLE_RATE).unwrap();
    for (i, wave) in waves.iter().enumerate() {
        check_wave(&format!("{name}_band{}", i + 1), wave);
    }

    let combined = bands.split(&signal, SAMPLE_RATE).unwrap();
    let values = combined.values().iter().flat_map(|z| [z.re, z.im]);
    check(&format!("{name}_combined"), SPEC_STRIDE, values);

    let (rows, frames) = (combined.rows(), combined.frames());
    let stem = mask(rows, frames, &grid(rows, frames, 0.5, 0.4))
        .primary(&combined)
        .unwrap();
    check_wave(&format!("{name}_merged"), &bands.merge(&stem).unwrap());
}

#[test]
fn one_band_at_33075_hz() {
    check_layout("1band_sr33075_hl384", one_band());
}

#[test]
fn two_bands_at_32000_hz() {
    check_layout("2band_32000", two_bands());
}

#[test]
fn three_bands_with_mid_side() {
    check_layout("3band_44100_mid", three_bands_mid_side());
}

#[test]
fn three_bands_with_mid_side_b2() {
    check_layout("3band_44100_msb2", three_bands_mid_side_b2());
}

#[test]
fn four_bands_v5() {
    check_layout("4band_44100", four_bands());
}

#[test]
fn four_bands_of_v5_1() {
    check_layout("4band_v3", four_bands_v5_1(false));
}

#[test]
fn four_bands_of_v5_1_with_stereo_n() {
    check_layout("4band_v3_sn", four_bands_v5_1(true));
}

#[test]
fn aggression_matches_for_both_stem_kinds() {
    for aggression in [30, 0, -30] {
        for (stem, accompaniment) in [("accompaniment", true), ("other", false)] {
            let mut mask = mask(12, 40, &grid(12, 40, 0.5, 0.45));
            mask.adjust_aggression(aggression, 5, accompaniment);
            check(
                &format!("aggression_{aggression}_{stem}"),
                MASK_STRIDE,
                mask.values().iter().copied(),
            );
        }
    }
}

#[test]
fn post_process_fades_up_long_runs_only() {
    const FRAMES: usize = 500;
    let inside = grid(6, FRAMES, 0.6, 0.3);
    let outside = grid(6, FRAMES, 0.1, 0.05);
    let runs = [0..90, 150..230, 240..330, 350..380, 420..500];
    for (name, runs) in [
        ("post_process_hit", &runs[..]),
        ("post_process_short_run", &runs[3..4]),
        ("post_process_no_hit", &[]),
    ] {
        let values: Vec<f32> = (0..inside.len())
            .map(|i| {
                let active = runs.iter().any(|run| run.contains(&(i % FRAMES)));
                if active { inside[i] } else { outside[i] }
            })
            .collect();
        let mut mask = mask(6, FRAMES, &values);
        mask.merge_artifacts(0.2);
        check(name, MASK_STRIDE, mask.values().iter().copied());
        assert_eq!(mask.values() == values, name != "post_process_hit");
    }
}

/// Runs one pass with the golden script's stand-in for the network: the window's middle frames times a gain.
fn run_windows(spec: &Spectrogram, shifted: bool) -> Mask {
    const WINDOW: usize = 48;
    const OFFSET: usize = 8;
    let plan = WindowPlan::new(spec.frames(), WINDOW, OFFSET, shifted).unwrap();
    let gains = grid(spec.rows(), plan.roi(), 0.5, 0.4);
    let mut mask = Mask::zeros(spec.rows(), spec.frames());
    let mut window = vec![0.0; 2 * spec.rows() * WINDOW];
    for index in 0..plan.count() {
        plan.fill(spec, spec.peak(), index, &mut window).unwrap();
        let (rows, _) = window.as_chunks::<WINDOW>();
        let output: Vec<f32> = rows
            .iter()
            .flat_map(|row| &row[OFFSET..WINDOW - OFFSET])
            .zip(&gains)
            .map(|(value, gain)| value * gain)
            .collect();
        plan.place(&output, index, &mut mask).unwrap();
    }
    mask
}

#[test]
fn windows_and_tta_average_match() {
    for frames in [100, 96] {
        let mut spec = Spectrogram::zeros(5, frames);
        for (i, value) in spec.values_mut().iter_mut().enumerate() {
            let (channel, row, frame) = (i / (5 * frames), i / frames % 5, i % frames);
            let (c, f, t) = (channel as f64, row as f64, frame as f64);
            *value = Complex32::new(
                (0.37 * f + 0.11 * t + c).sin() as f32,
                (0.23 * f - 0.07 * t + 2.0 * c).cos() as f32,
            );
        }
        let mut mask = run_windows(&spec, false);
        let name = format!("windows_{frames}");
        check(&name, MASK_STRIDE, mask.values().iter().copied());
        mask.average(&run_windows(&spec, true)).unwrap();
        let name = format!("windows_{frames}_tta");
        check(&name, MASK_STRIDE, mask.values().iter().copied());
    }
}

#[test]
fn a_silent_input_gives_silent_windows() {
    let spec = Spectrogram::zeros(3, 10);
    let plan = WindowPlan::new(10, 16, 4, false).unwrap();
    let mut window = vec![1.0; 2 * 3 * 16];
    plan.fill(&spec, spec.peak(), 0, &mut window).unwrap();
    assert!(window.iter().all(|value| *value == 0.0));
}

#[test]
fn stems_stay_finite_when_a_negative_exponent_meets_a_zero_mask() {
    let mut spec = Spectrogram::zeros(1, 2);
    spec.values_mut().fill(Complex32::new(1.0, 0.0));
    let mut mask = mask(1, 2, &[0.0, 1.0, 0.0, 1.0]);
    mask.adjust_aggression(-100, 0, true);
    let [primary, secondary] = [mask.primary(&spec), mask.secondary(&spec)].map(Result::unwrap);
    let real = |spec: &Spectrogram| spec.values().iter().map(|z| z.re).collect::<Vec<_>>();
    assert_eq!(real(&primary), [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(real(&secondary), [0.0; 4]);
}

#[test]
fn broken_layouts_are_rejected() {
    let breaks: [fn(&mut Layout); 7] = [
        |layout| layout.bands.clear(),
        |layout| layout.sr = 48_000,
        |layout| layout.bins = 100,
        |layout| layout.bands[0].hop = 65,
        |layout| layout.bands[0].lowpass = None,
        |layout| layout.bands[1].crop_stop = 514,
        |layout| layout.bands[1].highpass = fade([23, 44]),
    ];
    for (i, break_it) in breaks.iter().enumerate() {
        let mut layout = two_bands();
        break_it(&mut layout);
        assert!(VrBands::new(layout).is_err(), "case {i}");
    }
}
