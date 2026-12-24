// The songs chosen in "Add songs", before they are added: what counts as one, and what its card says.

import { songCount } from "./queue-text.ts";

export const AUDIO_EXTENSIONS = ["mp3", "m4a", "flac", "wav", "ogg", "opus"];

const AUDIO_ENDING = new RegExp(`\\.(${AUDIO_EXTENSIONS.join("|")})$`, "i");

/** A path is a file or a whole folder; the backend tells them apart. */
export interface Chosen {
  kind: "path" | "link";
  value: string;
}

export const chosenPath = (value: string): Chosen => ({ kind: "path", value });

/** The link as the backend keeps it; null when the text is not an http or https link. */
export function toLink(text: string): Chosen | null {
  const url = URL.parse(text.trim());
  return url && (url.protocol === "http:" || url.protocol === "https:") ? { kind: "link", value: url.href } : null;
}

/** A file or folder by its name, a link as it is. */
export function chosenName({ kind, value }: Chosen) {
  if (kind === "link") return value;
  const last = value.split(/[\\/]/).filter(Boolean).at(-1) ?? value;
  return last.replace(AUDIO_ENDING, "");
}

/** Windows paths ignore case. */
const key = ({ kind, value }: Chosen) => (kind === "path" ? value.toLowerCase() : value);

/** `list` with those of `added` that are not in it yet. */
export function withChosen(list: readonly Chosen[], added: readonly Chosen[]) {
  const byKey = new Map(list.map((song) => [key(song), song]));
  for (const song of added) if (!byKey.has(key(song))) byKey.set(key(song), song);
  return [...byKey.values()];
}

export const addLabel = (count: number) => (count === 0 ? "Add" : `Add ${songCount(count)}`);
