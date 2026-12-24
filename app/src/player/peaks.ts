// The picture of each stem: its loudest sample in each bar of the waveform.

type Decoded = Pick<AudioBuffer, "numberOfChannels" | "length" | "getChannelData">;

function barPeaks(stem: Decoded, bars: number) {
  const peaks = new Array<number>(bars).fill(0);
  for (let channel = 0; channel < stem.numberOfChannels; channel++) {
    const samples = stem.getChannelData(channel);
    for (let bar = 0; bar < bars; bar++) {
      const from = Math.floor((bar * stem.length) / bars);
      // At least one frame, so a stem shorter than the picture repeats frames instead of leaving gaps.
      const to = Math.max(from + 1, Math.floor(((bar + 1) * stem.length) / bars));
      for (let at = from; at < to; at++) peaks[bar] = Math.max(peaks[bar], Math.abs(samples[at] ?? 0));
    }
  }
  return peaks;
}

/** `bars` peaks per stem, 0 to 1. All are scaled to the loudest of the song, so that lanes compare. */
export function songPeaks(stems: readonly Decoded[], bars: number) {
  const peaks = stems.map((stem) => barPeaks(stem, bars));
  const loudest = Math.max(0, ...peaks.flat());
  return peaks.map((stem) => stem.map((peak) => (loudest > 0 ? peak / loudest : 0)));
}
