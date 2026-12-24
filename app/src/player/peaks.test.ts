import { describe, expect, it } from "vitest";
import { songPeaks } from "./peaks.ts";

const stem = (...channels: number[][]) => ({
  numberOfChannels: channels.length,
  length: channels[0].length,
  getChannelData: (at: number) => Float32Array.from(channels[at]),
});

/** 720 frames, ten to each of the 72 bars, silent but for the given ones. */
const frames = (loud: Record<number, number> = {}) => Array.from({ length: 720 }, (_, at) => loud[at] ?? 0);

describe("songPeaks", () => {
  it("is flat for silence", () => {
    expect(songPeaks([stem(frames())], 72)).toEqual([new Array(72).fill(0)]);
  });

  it("scales every stem to the loudest part of the song, of either sign and channel", () => {
    const [loud, quiet] = songPeaks([stem(frames(), frames({ 25: -0.5 })), stem(frames({ 719: 0.25 }))], 72);
    expect(loud).toEqual(new Array(72).fill(0).with(2, 1));
    expect(quiet).toEqual(new Array(72).fill(0).with(71, 0.5));
  });

  it("spreads fewer than 72 frames over all bars", () => {
    const [peaks] = songPeaks([stem([0.5, -1, 0])], 72);
    expect(peaks).toEqual([...new Array(24).fill(0.5), ...new Array(24).fill(1), ...new Array(24).fill(0)]);
  });
});
