import { describe, expect, it } from "vitest";
import { memoryGrid } from "./memory-grid.ts";

const drawn = (total: number, inUse: number, limit: number | null) =>
  memoryGrid(total, inUse, limit)
    .blocks.map(({ state }) => ({ used: "#", stem: ".", off: "-" })[state])
    .join("");

describe("memoryGrid", () => {
  it("draws one block per GB: in use, for Stem, off limits", () => {
    expect(drawn(16, 3, 14)).toBe("###...........--");
    expect(memoryGrid(16, 3, 14).label).toBe("16 GB graphics memory, 3 GB in use, limit 14 GB");
  });

  it("rounds what the driver reports to whole GB", () => {
    const card = memoryGrid(16311 / 1024, 2867 / 1024, null);
    expect(card.blocks).toHaveLength(16);
    expect(card.inUse).toBe(3);
  });

  it("has nothing off limits without a limit, or with one of the whole card", () => {
    expect(drawn(8, 0, null)).toBe("........");
    expect(drawn(8, 0, 8)).toBe("........");
    expect(memoryGrid(8, 0, 8).label).toBe("8 GB graphics memory, 0 GB in use, no limit");
  });

  it("lets what is in use win over what is off limits", () => {
    expect(drawn(8, 6, 4)).toBe("######--");
    expect(drawn(8, 8, 4)).toBe("########");
  });

  it("takes 2, 4 or 8 GB to a block above 32 GB", () => {
    expect(memoryGrid(32, 0, null).blocks).toHaveLength(32);
    expect(memoryGrid(48, 0, null).blocks).toHaveLength(24);
    expect(memoryGrid(80, 0, null).blocks).toHaveLength(20);
    expect(memoryGrid(192, 0, null).blocks).toHaveLength(24);
  });

  it("never shows a shared block as free for Stem", () => {
    expect(drawn(48, 3, 45)).toBe(`##${".".repeat(20)}--`);
  });

  it("keeps the last block of an odd total free without a limit", () => {
    expect(drawn(33, 0, null)).toBe(".".repeat(17));
  });
});
