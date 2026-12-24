//! `librosa.resample(res_type="polyphase")`, which is `scipy.signal.resample_poly` with its defaults: a Kaiser (beta 5)
//! windowed-sinc FIR and zero padding.

use std::f64::consts::PI;

use crate::{Error, Result};

const KAISER_BETA: f64 = 5.0;

/// Resamples between integer rates; the output has `ceil(len * to / from)` samples.
pub fn resample(signal: &[f64], from: u32, to: u32) -> Result<Vec<f64>> {
    if from == 0 || to == 0 {
        return Err(Error::InvalidParameter("sample rates must not be zero"));
    }
    if from == to {
        return Ok(signal.to_vec());
    }
    let divisor = gcd(from, to);
    Ok(resample_poly(
        signal,
        (to / divisor) as usize,
        (from / divisor) as usize,
    ))
}

/// `scipy.signal.resample_poly(x, up, down)` for coprime `up` and `down`.
fn resample_poly(signal: &[f64], up: usize, down: usize) -> Vec<f64> {
    let max_rate = up.max(down);
    let half_len = 10 * max_rate;
    let taps = lowpass_taps(2 * half_len + 1, 1.0 / max_rate as f64, up as f64);
    // Only every up-th sample of the upsampled signal is non-zero, so each output uses one of `up` filter phases.
    // Phases are stored newest tap last to run forward over the signal.
    let phases: Vec<Vec<f64>> = (0..up)
        .map(|phase| {
            let mut phase: Vec<f64> = taps.iter().skip(phase).step_by(up).copied().collect();
            phase.reverse();
            phase
        })
        .collect();

    (0..(signal.len() * up).div_ceil(down))
        .map(|out| {
            let at = out * down + half_len;
            let phase = &phases[at % up];
            // The phase covers signal[end - phase.len()..end]; samples outside the signal are zero.
            let end = at / up + 1;
            let skip = phase.len().saturating_sub(end);
            signal
                .iter()
                .skip(end.saturating_sub(phase.len()))
                .zip(&phase[skip..])
                .map(|(sample, tap)| sample * tap)
                .sum()
        })
        .collect()
}

/// `scipy.signal.firwin(count, cutoff, window=("kaiser", 5.0)) * gain`, normalised to unit DC gain first.
fn lowpass_taps(count: usize, cutoff: f64, gain: f64) -> Vec<f64> {
    let alpha = (count - 1) as f64 / 2.0;
    let taps: Vec<f64> = (0..count)
        .map(|n| {
            let m = n as f64 - alpha;
            let ratio = m / alpha;
            sinc(cutoff * m) * bessel_i0(KAISER_BETA * (1.0 - ratio * ratio).sqrt())
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    taps.iter().map(|tap| tap / sum * gain).collect()
}

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// Modified Bessel function of the first kind, order 0, by its power series.
fn bessel_i0(x: f64) -> f64 {
    let quarter_sq = x * x / 4.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..200 {
        term *= quarter_sq / f64::from(k * k);
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
