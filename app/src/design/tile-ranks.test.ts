import { describe, expect, it } from "vitest";
import { rankTiles } from "./tile-ranks.ts";

const ranked = (...sizes: [number, number, number]) => {
  const [models, runtime, converter] = sizes.map((size, at) => ({ name: String(at), text: "", size }));
  return rankTiles([models, runtime, converter]).map(({ name, share }) => [name, Math.round(share)]);
};

describe("rankTiles", () => {
  it("puts the largest first, with each share of the whole", () => {
    expect(ranked(6, 16, 9)).toEqual([
      ["1", 52],
      ["2", 29],
      ["0", 19],
    ]);
  });

  it("gives three empty tiles the same share, in the order given", () => {
    expect(ranked(0, 0, 0)).toEqual([
      ["0", 33],
      ["1", 33],
      ["2", 33],
    ]);
  });
});
