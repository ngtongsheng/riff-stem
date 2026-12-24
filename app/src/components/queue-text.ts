// The words of the main screen that follow from the queue and the folder.

import type { Song } from "../api.ts";

export const songCount = (count: number) => `${count} ${count === 1 ? "song" : "songs"}`;

export const queueTitle = (songs: readonly Song[], running: boolean) =>
  running ? `Splitting ${songCount(songs.length)}` : `Queue · ${songs.length}`;

/** How many songs a press of "Split" takes: every one that is not Done. */
export const toSplit = (songs: readonly Song[]) => songs.filter((song) => song.state !== "done").length;

export const splitLabel = (count: number) => `Split ${songCount(count)}`;

/** The last `count` folders of a path, such as "Music\\Stems". */
export const lastFolders = (folder: string, count: number) =>
  folder.split(/[\\/]/).filter(Boolean).slice(-count).join("\\");

export const saveToText = (folder: string) => `Save to ${lastFolders(folder, 2)}`;
