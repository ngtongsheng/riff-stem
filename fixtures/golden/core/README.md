# Core audio fixtures

Test tones for `riff-stem-core` audio decoding. Made once on the desktop with `ffmpeg N-122609-g364d5dda91` and committed; never regenerated in tests.

Stereo tone: left 1 kHz, right 2 kHz, 1 s, 48 kHz, amplitude 0.5. `BASE` is:

```
ffmpeg -v error -y -filter_complex "sine=f=1000:r=48000:d=1[l];sine=f=2000:r=48000:d=1[r];[l][r]amerge=inputs=2,volume=0.5"
```

| File | Command (after `BASE`) |
|---|---|
| `tone-48k-stereo.wav` | `-c:a pcm_s16le tone-48k-stereo.wav` |
| `tone-48k-stereo.flac` | `-c:a flac tone-48k-stereo.flac` |
| `tone-48k-stereo.mp3` | `-c:a libmp3lame -b:a 64k tone-48k-stereo.mp3` |
| `tone-48k-stereo.ogg` | `-c:a libvorbis -q:a 0 tone-48k-stereo.ogg` |
| `tone-48k-stereo.m4a` | `-c:a aac -b:a 48k tone-48k-stereo.m4a` |
| `tone-48k-stereo.opus` | `-c:a libopus -b:a 32k tone-48k-stereo.opus` (symphonia cannot decode Opus: exercises the ffmpeg fallback) |

Mono tone: 1 kHz, 0.5 s, 22.05 kHz, amplitude 0.5 (0.5 s keeps the fixtures under 300 KB):

```
ffmpeg -v error -y -f lavfi -i "sine=f=1000:r=22050:d=0.5,volume=0.5" -c:a pcm_s16le tone-22k-mono.wav
```
