# Changelog

## 0.3.0

This release is about the look of Stem, the desktop app for Windows (`Stem_0.3.0_x64-setup.exe`). The `sstem` command has no change.

### Changed

- Stem has a new look, shared with the other apps of the same maker: new buttons, cards, sliders, dialogs, drop area and Settings screen.
- New app icon, also shown in the bar at the top.
- "Export" opens a new window. It shows the last two folders of "To"; hold the pointer over it for the full path.
- Small fixes to spacing, to keyboard focus outlines and to the empty queue.

### Not tested

- Not repeated by hand, as their files did not change: splitting and playing a song (check 4 of the manual list), a changed cache folder (check 6) and a split on a PC without an NVIDIA card (check 7).
- Mac build passed, app not run on a Mac.
- No new smoke-test row for this release. One split was run on the GPU with the release build instead.
- Linux: the build has never been run on a Linux machine.
- macOS: the command line was last run on a Mac at v0.1.0 (Apple M1).
- Stem: Browse, drag and drop and moving the window with the mouse have not been tried by hand.

## 0.2.0

### Added

- **Stem**, a desktop app for Windows (x86-64): `Stem_0.2.0_x64-setup.exe`. Split songs, listen to the stems and export them. The installer is unsigned, so Windows SmartScreen warns: choose "More info", then "Run anyway".
- M4A output (`--format m4a`, AAC-LC 256 kbps), written through ffmpeg. When PATH has none, Windows and Linux now download a pinned LGPL build, for this and for Opus input; on macOS run `brew install ffmpeg`.
- `--no-normalize` keeps the stems at the input's level instead of scaling loud ones down to a peak of 0.9.
- `models pull` also fetches what this machine needs to run a model: the runtime libraries, and ffmpeg when PATH has none.

### Fixed

- Ctrl+C stops `separate` cleanly: yt-dlp is stopped and the report marks unfinished inputs as cancelled (exit code 130, or 7 when some inputs had finished). A model download under way finishes first; a second Ctrl+C exits at once.
- ONNX Runtime no longer prints plain-text error lines into the NDJSON on stderr (seen with `--preset fast` on CUDA).
- The release archives include `THIRD-PARTY-NOTICES.md`, with the licence of the statically linked LAME.

### Renamed from riff-stem (breaking)

The old names have no aliases.

| What | v0.1.0 | 0.2.0 |
|---|---|---|
| Command | `riff-stem` | `sstem` |
| Installer scripts | under the old name | `sstem-installer.sh`, `sstem-installer.ps1` |
| Environment variables | `RIFF_STEM_*` | `SSTEM_*` |
| Cache and config folder name | `riff-stem` | `sstem` |
| File beside the stems | `<name>.riff-stem.json` | `<name>.sstem.json` |
| Agent skill | `skills/riff-stem` | `skills/sstem` |

Old `.riff-stem.json` files are not read: running the same command again separates again and replaces the stems. The JSON contract is now 1.2.0, and `doctor` also reports the ffmpeg path.

To upgrade by hand:

1. Remove the old program: delete `riff-stem` (`riff-stem.exe` on Windows) from `~/.cargo/bin`. It stays until you do.
2. To keep downloaded models, rename the cache folder before the first `sstem` run, and delete the `tools` folder inside it (downloaded again when needed). Otherwise everything downloads again. VR models are downloaded and converted again either way. The folder is `%LOCALAPPDATA%\riff-stem` on Windows, `~/Library/Caches/riff-stem` on macOS and `~/.cache/riff-stem` on Linux.
3. To keep saved settings, rename the config folder: `%APPDATA%\riff-stem` on Windows, `~/Library/Application Support/riff-stem` on macOS and `~/.config/riff-stem` on Linux.
4. Rename any `RIFF_STEM_*` variables, and give your agents the new skill.

### Known limits

- Memory on the CPU: without a usable NVIDIA card, or after a fallback from it, the default `best` model needs about 21 GB of memory, about 14 GB of it in RAM (measured on 30 s and 68 s of audio, not on a full song). Use `fast` there (`--preset fast`, "Fast" in Stem): it peaked under 3 GB of RAM on a song of about 4 minutes. Measured with the command line on Windows.

### Not tested

- macOS: the command line was last run on a Mac at v0.1.0 (Apple M1).
- Linux: the build has never been run on a Linux machine.
- Stem: Browse, drag and drop and moving the window with the mouse have not been tried by hand.
