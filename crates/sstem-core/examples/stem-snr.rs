//! SNR in dB of a float WAV against a reference, for `scripts/smoke.sh` (device output against CPU output).
//!
//! `stem-snr <reference.wav> <test.wav> <min-db>` prints the SNR and exits 1 below `min-db`, or when the files
//! cannot be read or differ in channels, rate or length.

use std::process::ExitCode;

use hound::{WavReader, WavSpec};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = match args.as_slice() {
        [reference, test, min_db] => min_db.parse::<f64>().ok().map(|db| (reference, test, db)),
        _ => None,
    };
    let Some((reference, test, min_db)) = parsed else {
        eprintln!("usage: stem-snr <reference.wav> <test.wav> <min-db>");
        return ExitCode::from(2);
    };
    match snr(reference, test) {
        Ok(db) => {
            println!("{db:.2}");
            // A NaN SNR compares false, so it fails too.
            if db >= min_db {
                ExitCode::SUCCESS
            } else {
                eprintln!("stem-snr: {db:.2} dB is below {min_db} dB");
                ExitCode::FAILURE
            }
        }
        Err(message) => {
            eprintln!("stem-snr: {message}");
            ExitCode::FAILURE
        }
    }
}

fn snr(reference: &str, test: &str) -> Result<f64, String> {
    let (reference_spec, reference) = read(reference)?;
    let (test_spec, test) = read(test)?;
    if reference_spec != test_spec {
        return Err(format!(
            "formats differ: {reference_spec:?} and {test_spec:?}"
        ));
    }
    if reference.len() != test.len() {
        return Err(format!(
            "lengths differ: {} and {} samples",
            reference.len(),
            test.len()
        ));
    }
    let (mut signal, mut noise) = (0.0_f64, 0.0_f64);
    for (&r, &t) in reference.iter().zip(&test) {
        signal += f64::from(r).powi(2);
        noise += f64::from(r - t).powi(2);
    }
    Ok(if noise == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (signal / noise).log10()
    })
}

fn read(path: &str) -> Result<(WavSpec, Vec<f32>), String> {
    let explain = |e: hound::Error| format!("cannot read {path}: {e}");
    let mut reader = WavReader::open(path).map_err(explain)?;
    let spec = reader.spec();
    let samples = reader
        .samples::<f32>()
        .collect::<Result<_, _>>()
        .map_err(explain)?;
    Ok((spec, samples))
}
