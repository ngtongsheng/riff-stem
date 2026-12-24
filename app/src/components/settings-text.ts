// The words and numbers of the Settings screen that follow from what the backend reports.

import type { CachePart } from "../api.ts";
import { lastFolders } from "./queue-text.ts";

const MIB = 1024 ** 2;
const GIB = 1024 ** 3;

/** "1.6 GB"; below 0.1 GB it is "42 MB". */
export const sizeText = (bytes: number) =>
  bytes < GIB / 10 ? `${Math.round(bytes / MIB)} MB` : `${(bytes / GIB).toFixed(1)} GB`;

export const folderText = (folder: string) => lastFolders(folder, 3);

/** The whole GB the "Memory limit" slider runs over on a card. */
export function limitRange(totalMib: number) {
  const max = Math.round(totalMib / 1024);
  return { min: max < 8 ? 1 : 4, max };
}

/** Where the slider stands: a saved limit of the whole card or more is none, and is drawn as the right end. */
export const shownLimit = (saved: number | null, max: number) => Math.min(saved ?? max, max);

/** What is saved for a slider position: all the way right is no limit. */
export const savedLimit = (picked: number, max: number) => (picked >= max ? null : picked);

export const PART_NAMES: Record<CachePart, string> = { models: "Models", runtime: "GPU runtime", tools: "Converter" };

export const keptText = (kept: readonly CachePart[]) =>
  `Kept because it is in use: ${kept.map((part) => PART_NAMES[part]).join(", ")}. Restart Stem, then clear again.`;
