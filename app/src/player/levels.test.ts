import { describe, expect, it } from "vitest";
import { type LaneSetting, laneGains, NEW_LANE } from "./levels.ts";

const lane = (setting: Partial<LaneSetting> = {}) => ({ ...NEW_LANE, ...setting });

describe("laneGains", () => {
  it("turns volume 0 to 100 into gain 0 to 1", () => {
    expect(laneGains([lane(), lane({ volume: 80 }), lane({ volume: 0 })])).toEqual([1, 0.8, 0]);
  });

  it("silences a muted lane", () => {
    expect(laneGains([lane({ muted: true }), lane()])).toEqual([0, 1]);
  });

  it("silences every lane without solo while one has it", () => {
    expect(laneGains([lane({ solo: true, volume: 50 }), lane(), lane({ solo: true })])).toEqual([0.5, 0, 1]);
  });

  it("lets mute win over solo on the same lane", () => {
    expect(laneGains([lane({ muted: true, solo: true }), lane()])).toEqual([0, 0]);
  });
});
