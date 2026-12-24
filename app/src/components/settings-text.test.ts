import { describe, expect, it } from "vitest";
import { folderText, keptText, limitRange, savedLimit, shownLimit, sizeText } from "./settings-text.ts";

const MIB = 1024 ** 2;
const GIB = 1024 ** 3;

describe("size text", () => {
  it("reads in GB with one decimal", () => {
    expect(sizeText(1.6 * GIB)).toBe("1.6 GB");
    expect(sizeText(212.44 * GIB)).toBe("212.4 GB");
    expect(sizeText(GIB / 10)).toBe("0.1 GB");
  });

  it("reads in MB below 0.1 GB", () => {
    expect(sizeText(GIB / 10 - 1)).toBe("102 MB");
    expect(sizeText(42 * MIB)).toBe("42 MB");
    expect(sizeText(0)).toBe("0 MB");
  });
});

describe("folder text", () => {
  it("shows the last three parts of the folder in use", () => {
    expect(folderText("C:\\Users\\Me\\AppData\\Local\\sstem")).toBe("AppData\\Local\\sstem");
    expect(folderText("D:\\sstem")).toBe("D:\\sstem");
  });
});

describe("memory limit", () => {
  it("runs from 4 GB to the whole card", () => {
    expect(limitRange(16311)).toEqual({ min: 4, max: 16 });
    expect(limitRange(8188)).toEqual({ min: 4, max: 8 });
  });

  it("runs from 1 GB on a card under 8 GB", () => {
    expect(limitRange(6144)).toEqual({ min: 1, max: 6 });
  });

  it("is off at the right end", () => {
    expect(savedLimit(16, 16)).toBeNull();
    expect(savedLimit(14, 16)).toBe(14);
    expect(shownLimit(null, 16)).toBe(16);
    expect(shownLimit(14, 16)).toBe(14);
    // Saved on a bigger card.
    expect(shownLimit(20, 16)).toBe(16);
  });
});

describe("what stayed", () => {
  it("names the parts as the tiles do", () => {
    expect(keptText(["runtime", "tools"])).toBe(
      "Kept because it is in use: GPU runtime, Converter. Restart Stem, then clear again.",
    );
  });
});
