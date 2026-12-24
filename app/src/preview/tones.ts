// Made-up stems for the player boards. The mocked backend returns only a seed for each, and decoding is replaced by
// drawing a tone from it: a real decode outlasts the screenshot, which runs on a virtual clock.

import { WAVEFORM_BARS } from "../design/waveform.tsx";

const RATE = 8000;

/** How high bar `at` of the board's made-up song is, 0 to 1. */
export const drawnPeak = (at: number, seed: number) =>
  Math.abs(Math.sin(at * 0.37 * seed) + Math.sin(at * 0.13 + seed)) / 2;

/** What the mocked backend returns for a stem. */
export const toneBytes = (seed: number) => new Float64Array([seed]).buffer;

/** A tone of `seconds` for each seed, its loudness following the shape drawn on the board. */
export function mockDecoding(seconds: number) {
  AudioContext.prototype.decodeAudioData = async function (bytes) {
    const [seed] = new Float64Array(bytes);
    const buffer = this.createBuffer(1, seconds * RATE, RATE);
    const samples = buffer.getChannelData(0);
    for (let frame = 0; frame < samples.length; frame++) {
      const loudness = drawnPeak(Math.floor((frame * WAVEFORM_BARS) / samples.length), seed);
      samples[frame] = frame % 2 === 0 ? loudness : -loudness;
    }
    return buffer;
  };
}
