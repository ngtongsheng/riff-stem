import { describe, expect, it } from "vitest";
import { toggleStem } from "./stem-choice.ts";

const all = ["vocals", "instrumental"];

describe("toggleStem", () => {
  it("leaves a stem out and takes it back", () => {
    expect(toggleStem(all, null, "vocals")).toEqual(["instrumental"]);
    expect(toggleStem(all, ["instrumental"], "vocals")).toBeNull();
  });

  it("keeps at least one stem on", () => {
    expect(toggleStem(all, ["instrumental"], "instrumental")).toEqual(["instrumental"]);
    expect(toggleStem(["vocals"], null, "vocals")).toBeNull();
  });
});
