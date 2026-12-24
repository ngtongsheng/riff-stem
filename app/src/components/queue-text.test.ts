import { describe, expect, it } from "vitest";
import type { Song } from "../api.ts";
import { exportText, lastExportEnd, queueTitle, saveToText, splitLabel, toSplit } from "./queue-text.ts";

const songs: Song[] = [
  { id: 1, name: "a", state: "done", model: "m", folder: "f", stems: ["vocals"] },
  { id: 2, name: "b", state: "ready" },
  { id: 3, name: "c", state: "failed", reason: "r" },
  { id: 4, name: "d", state: "splitting", progress: 0.5 },
];

describe("counts", () => {
  it("counts the whole queue in the title", () => {
    expect(queueTitle(songs, false)).toBe("Queue · 4");
    expect(queueTitle(songs, true)).toBe("Splitting 4 songs");
    expect(queueTitle(songs.slice(0, 1), true)).toBe("Splitting 1 song");
  });

  it("splits every song that is not done", () => {
    expect(toSplit(songs)).toBe(3);
    expect(toSplit(songs.slice(0, 1))).toBe(0);
    expect(splitLabel(1)).toBe("Split 1 song");
    expect(splitLabel(0)).toBe("Split 0 songs");
  });
});

describe("how a save ended", () => {
  const saved = { name: "a", destination: "C:\\Users\\Me\\Music\\Stems\\a" };
  const failed = { ...saved, name: "b", error: "the disk is full" };

  it("says where the files are or why there are none", () => {
    expect(exportText(saved)).toBe("a was saved to Music\\Stems\\a");
    expect(exportText(failed)).toBe("b was not saved: the disk is full");
  });

  it("does not hide a failure behind a later success", () => {
    expect(lastExportEnd([failed, saved])).toBe(failed);
    expect(lastExportEnd([saved, { ...saved, name: "c" }])?.name).toBe("c");
    expect(lastExportEnd([])).toBeUndefined();
  });
});

describe("path text", () => {
  it("shows the last two folders", () => {
    expect(saveToText("C:\\Users\\Me\\Music\\Stems")).toBe("Save to Music\\Stems");
    expect(saveToText("D:/Audio/Out/")).toBe("Save to Audio\\Out");
    expect(saveToText("D:\\")).toBe("Save to D:");
  });
});
