# Smoke test

`scripts/smoke.sh` builds the CLI in release mode and checks it end to end on this machine: `doctor`, `best` on
`auto`, the cached rerun, `best` on the CPU, device output against CPU output (SNR >= 40 dB per stem), `fast`, FLAC,
a YouTube link and a missing input. Every check prints `pass` or `FAIL`; the last line is a row for the table below,
and the exit code is non-zero when a check failed. It needs git, Rust (rustup) and bash.

## Run

| Platform | Shell | Command | Expected `auto` |
|---|---|---|---|
| Windows | git-bash | `bash scripts/smoke.sh windows [song file]` | `cuda` |
| Linux | bash | `bash scripts/smoke.sh linux <song file>` | `cuda` |
| macOS (Apple silicon) | bash (3.2 is enough) | `bash scripts/smoke.sh macos <song file>` | `coreml` |

- The song file defaults to `$SSTEM_SCRATCH/eval/mix.wav` (`scratch/eval/mix.wav` when unset). Without that
  file, pass any song.
- Windows links the models, libraries and tools from `$SSTEM_SCRATCH/cache` into a temporary cache.
- Linux and macOS start with an empty temporary cache, so the run also tests the downloads (several GB; set `TMPDIR`
  if the temporary directory is small). They need the models to be public on Hugging Face.
- `SSTEM_CACHE` overrides the cache on every platform and is used as it is.
- Windows and Linux expect an NVIDIA GPU. sstem has no DirectML support, so on Windows without NVIDIA `auto` is the CPU and
  the GPU checks fail.

## Desktop app

`bash scripts/smoke-app.sh` builds Stem and opens it once, with an empty temporary cache and no settings. It passes when
the window shows the main screen. It loads no model and does not use the graphics card. Windows only; elsewhere it prints
that it skipped. It adds no row to the table below.

## Results

Add the printed row, then commit. Seconds is the wall time of a `best` run on `auto` with everything downloaded (the
FLAC check). A `+` after the commit means the build had uncommitted changes.

| Date | Platform | OS | GPU | Commit | Device | Seconds | SNR vocals / instrumental (dB) | Failures |
|---|---|---|---|---|---|---|---|---|
| 2026-12-22 | windows | Windows 10.0-26300 | NVIDIA GeForce RTX 5060 Ti | 23fd89e+ | cuda | 6.5 | 48.17 / 52.77 | none |
| 2026-12-24 | macos | macOS 27.2.1 | Apple M1 | a87698f | coreml | 667.8 | 46.92 / 51.04 | none |
| 2026-12-24 | windows | Windows 10.0-26300 | NVIDIA GeForce RTX 5060 Ti | 35ca540 | cuda | 11.2 | 48.16 / 52.76 | none |
| 2026-12-25 | windows | Windows 10.0-26300 | NVIDIA GeForce RTX 5060 Ti | 6a93268 | cuda | 17.5 | 48.17 / 52.77 | none |

## Manual checks

Do these after a release is published; the script does not cover them.

1. Installer one-liner, on Linux and macOS:

   ```sh
   curl --proto '=https' --tlsv1.2 -LsSf https://github.com/ngtongsheng/sstem/releases/latest/download/sstem-installer.sh | sh
   ```

   On Windows (PowerShell):

   ```powershell
   powershell -ExecutionPolicy Bypass -c "irm https://github.com/ngtongsheng/sstem/releases/latest/download/sstem-installer.ps1 | iex"
   ```

   Then open a new shell and check `sstem --version`.
2. First run on a machine without Rust (and without yt-dlp or deno): install with the one-liner, then run
   `sstem doctor` and `sstem separate <youtube link> --out stems`. Models, GPU libraries and tools download on
   their own, and both stems play.
