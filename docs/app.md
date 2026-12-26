# Stem, the desktop app

Stem splits songs into stems, such as vocals and backing, on your own Windows PC. It needs no terminal. It runs the
same models as the [`sstem` command](../README.md) and shares its downloads.

The pictures use made-up songs, paths and sizes.

## Install

1. Open the [latest release](https://github.com/ngtongsheng/sstem/releases/latest) and download the file whose name ends
   in `_x64-setup.exe` (for version 0.3.0, `Stem_0.3.0_x64-setup.exe`).
2. Start it. The installer is not signed, so Windows SmartScreen says "Windows protected your PC". Choose "More info",
   then "Run anyway".
3. Follow the installer. It installs Stem for your account only and asks for no administrator rights. If Microsoft Edge
   WebView2 is missing, the installer downloads it.
4. Install the
   [Microsoft Visual C++ 2015-2022 x64 redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe) unless the PC
   already has it. Many PCs do. The Stem installer does not install it, and songs cannot be split without it.

## First run

![Three songs in the queue: one done, one splitting, one downloading](images/main-splitting.png)

Stem starts on the model "Best · Mel-Band Roformer". Add a song and press "Split 1 song". The first split downloads
what your PC needs, and the song shows "Downloading" meanwhile:

| Your PC | GPU runtime | "Best" model |
|---|---|---|
| NVIDIA card | 1.36 GB, about 1.8 GB on disk | 458 MB |
| No usable NVIDIA card | 83 MB | 914 MB |

Later splits of files on your PC need no internet. Other things are downloaded when you first need them: another model,
the VR converter for the first VR model (about 210 MB, 850 MB on disk), tools for the first link, and ffmpeg for Opus
input or M4A export when your PC has none.

## Add songs

![The "Add songs" window with two chosen files](images/add-songs-chosen.png)

Press "Add songs", then use any of these:

- Click the dashed box to pick files: MP3, M4A, FLAC, WAV, OGG or Opus.
- Drop files or folders on the window. A folder brings in the songs of its subfolders too.
- Paste a web link, for example from YouTube.

Press "Add 2 songs" (the number follows your list) to put them in the queue, or "Cancel" to leave it as it is. You can also drop files straight onto the
main screen. A song that is already in the queue is not added twice. The queue is empty again after you close Stem.

## Choose a model

![The "Choose a model" window](images/choose-model.png)

Click the card under "Model". Each card shows the stems a model makes and its download size. Of the two presets, "Best" separates
better and "Fast" is a small model for a quicker result or a small card. The
[VR model table](../README.md#vr-architecture-models) says what many of the others are for.

- Click a card to choose it. A model that is not on disk yet is downloaded when you split.
- The arrow icon downloads a model now.
- The bin icon deletes a model from disk, without asking first. The chosen model and a running one have no bin.
- The list scrolls. "Close" or Escape leaves the choice as it is.

## Settings of a split

![The main screen with the queue and the settings of a split](images/main-idle.png)

The right card holds what the next split does. The picture shows "Fast" chosen.

- "Keep stems": switch off the stems you do not want. At least one stays on.
- "Keep original levels" (on at first): off turns loud stems down to a peak of 0.9.
- "30 s sample only": splits 30 seconds from the middle, to try a model quickly.
- MDX-Net models add "Overlap" and "Denoise". VR models add "Window", "Aggression", "Test-time augmentation" and
  "Post-process". Hold the pointer over the "i" beside a setting to read what it does. "Best" has none of these.

Choosing another model sets "Keep stems" and the model's own settings back to their defaults.

"Split 3 songs" splits every song that is not "Done", including failed ones. A running split keeps the settings it
started with, and songs added meanwhile join it. The X beside a song removes it, and "Cancel all" stops the split. A
download that has started still finishes in the background. If the graphics card cannot be used, a warning on the main
screen says that the CPU is used and why. The CPU needs far more
[memory for "Best"](#what-it-needs).

## Player

![The player with a vocals lane and a backing lane](images/player.png)

When a song is "Done", its round button opens the player. Press play below.

- Each stem has its own lane with a volume slider. "M" mutes the lane, "S" plays only the soloed lanes.
- Drag the bar at the bottom to move through the song.
- "Split again with another model" puts the song back to "Ready" and opens "Choose a model". Then press "Split".
- The arrow at the top left goes back. Volumes, mutes and solos are not remembered.

## Export

![The export window over the player](images/export.png)

Press "Export" in the player.

- "Separate stems" saves one file per stem, each at its own level. The lane controls do not change these files.
- "One mixed file" saves what you hear, with volume, mute and solo applied.
- Formats: WAV, FLAC, MP3 or M4A.
- "To" is the song's own folder. "Browse" picks another.

Files are named like `Midnight Drive.vocals.mp3` or `Midnight Drive.mix.mp3`, and a file of the same name is replaced.
The one exception: a FLAC stem belonging to another split is left alone and you get an error.

## Settings

![The Settings screen with the graphics card and the disk use](images/settings.png)

The "Settings" button is at the top right. The left card is about your NVIDIA card:

- "Run on": "Auto" uses the card when it can and the CPU otherwise. "CUDA" uses the card or fails. "CPU" never uses it.
- "Precision": leave it on "Auto" unless you know you need fp16 or fp32.
- "Memory limit" counts from the whole card, including what other programs already use. With a 14 GB limit and 3 GB
  in use, Stem gets 11 GB. All the way to the right means no limit.

The right card shows what Stem keeps on disk: models, the GPU runtime and "Converter". "Converter" is all the helper
tools: the VR converter, the link downloader and ffmpeg.

- "Change" picks where these go. Stem uses a folder named `sstem` inside the one you pick, and refuses one that already
  holds other files. The new place counts from the next start of Stem. Nothing is moved or deleted, so things download
  again and the old folder stays. To free its space, press "Clear cache" before you restart.
- "Open folder" opens the folder in use now.
- "Clear cache" asks first, then deletes the models, the GPU runtime and the tools (the `models`, `ort`, `cuda` and
  `tools` folders) in the folder in use. Your stems and settings stay. In the default folder this also clears them for
  the `sstem` command. It is not possible during a split, a download or an export. A part that is still loaded stays,
  with a note to restart Stem and clear again.

## Where files go

| What | Where |
|---|---|
| Stems, as FLAC | `Music\Stems\<song>\<song>.<stem>.flac`; "Browse" under the queue changes `Music\Stems` |
| A 30 s sample | a separate `<song>.sample` folder, so it never replaces the full song |
| Another song with the same name | `<song> (2)` |
| Exports | the song's folder, unless you pick another |
| Models, GPU runtime and tools | `%LOCALAPPDATA%\sstem`, unless changed in Settings |
| Your choices in the app | `%APPDATA%\sstem\app.json` |

Splitting the same song again replaces its stems. Beside the stems is a small `<song>.sstem.json` file that records how
they were made. The environment variables `SSTEM_CACHE` and `SSTEM_CONFIG`, when set, move the last two rows.

## What it needs

- Windows on an x64 PC.
- The Visual C++ redistributable ([install step 4](#install)).
- For speed, an NVIDIA card with a driver that reports CUDA 13.2 or newer. Settings shows the number. No CUDA toolkit
  is needed.
- Internet for the first downloads and for links.

Without such a card or driver, Stem runs on the CPU, which is much slower.

**Choose "Fast" on the CPU.** This is a known limit: there "Best" needs about 21 GB of memory, about 14 GB of it in RAM,
while "Fast" needed under 3 GB of RAM for a song of about 4 minutes. Stem starts on "Best", so change the model before
the first split. The same applies with "Run on" set to "CPU", and when Stem warns that it uses the CPU instead of the
graphics card. The peaks were measured with the `sstem` command, not in Stem itself
([all numbers](../README.md#memory-on-the-cpu)).

## Limits

- The installer is not signed, so Windows warns when you start it.
- AMD and Intel graphics cards are not used. Those PCs run on the CPU.
- The UVR models (most of the list, all but "Best" and "Fast") have no declared licence. Whether your use is allowed is
  for you to check with each model's author. See [model licences](../README.md#model-licences-and-attribution).
