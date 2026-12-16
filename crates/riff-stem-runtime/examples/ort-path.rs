//! Prints the base ONNX Runtime library's path, fetching it into `scratch/cache` first. `scripts/check.sh` exports
//! it as `ORT_DYLIB_PATH` for the engine's CPU tests (D12).

use std::path::Path;
use std::process::ExitCode;

use riff_stem_runtime::{
    Cache, Event,
    ort_lib::{self, OrtSet},
};

fn main() -> ExitCode {
    let cache = Cache::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scratch/cache"));
    let mut events = |event: Event| {
        if let Event::Download { what, done, total } = event
            && done == total
        {
            eprintln!("ort-path: fetched {what} ({total} bytes)");
        }
    };
    match ort_lib::ensure(&cache, OrtSet::Base, &mut events) {
        Ok(path) => {
            println!("{}", path.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ort-path: {error}");
            ExitCode::FAILURE
        }
    }
}
