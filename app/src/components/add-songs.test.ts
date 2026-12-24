import { describe, expect, it } from "vitest";
import { addLabel, chosenName, chosenPath, toLink, withChosen } from "./add-songs-list.ts";

describe("links", () => {
  it("takes http and https links, trimmed", () => {
    expect(toLink("  https://example.com/a?v=1 ")).toEqual({ kind: "link", value: "https://example.com/a?v=1" });
    expect(toLink("HTTP://Example.com/b")?.value).toBe("http://example.com/b");
  });

  it("refuses other text", () => {
    for (const text of ["", "example.com", "ftp://example.com/c", "file:///C:/song.mp3", "--exec", "https://"]) {
      expect(toLink(text), text).toBeNull();
    }
  });
});

describe("chosen songs", () => {
  it("names a file without its audio ending, a folder whole and a link as it is", () => {
    expect(chosenName(chosenPath("C:\\Music\\Glass Harbor.MP3"))).toBe("Glass Harbor");
    expect(chosenName(chosenPath("C:\\Music\\Live vol.2\\"))).toBe("Live vol.2");
    expect(chosenName({ kind: "link", value: "https://example.com/a.mp3" })).toBe("https://example.com/a.mp3");
  });

  it("keeps one of each, in the order chosen", () => {
    const first = withChosen([], [chosenPath("C:\\a.mp3"), chosenPath("C:\\b.mp3"), chosenPath("C:\\a.mp3")]);
    const link = toLink("https://example.com/x");
    const list = withChosen(first, [chosenPath("c:\\B.MP3"), ...(link ? [link, link] : [])]);
    expect(list.map((song) => song.value)).toEqual(["C:\\a.mp3", "C:\\b.mp3", "https://example.com/x"]);
  });

  it("says how many songs the button adds", () => {
    expect(addLabel(0)).toBe("Add");
    expect(addLabel(1)).toBe("Add 1 song");
    expect(addLabel(3)).toBe("Add 3 songs");
  });
});
