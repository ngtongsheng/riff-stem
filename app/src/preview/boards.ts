// What the mocked backend holds for each board: the songs and values on the design PNGs.

import type { AppState, Song, SplitSettings } from "../api.ts";

export interface Board {
  state: AppState;
  /** The accessible name of a tooltip that the picture shows open. */
  tooltip?: string;
  /** Opens "Add songs" with these files dropped on it. */
  addSongs?: string[];
}

const SPLIT: SplitSettings = {
  model: "fast",
  stems: null,
  noNormalize: true,
  sample: false,
  overlap: null,
  denoise: false,
  window: null,
  aggression: null,
  tta: false,
  postProcess: false,
  device: "auto",
  precision: "auto",
};

const NAMES = ["Midnight Drive", "Paper Boats", "Lantern Hill"];
const READY: Song[] = NAMES.map((name, index) => ({ id: index + 1, name, state: "ready" }));

const IDLE: AppState = {
  songs: READY,
  running: false,
  split: SPLIT,
  lastModel: "fast",
  saveTo: "C:\\Users\\Me\\Music\\Stems",
  cpuFallback: null,
  settingsNotice: null,
};

const DONE: Song = {
  id: 1,
  name: NAMES[0],
  state: "done",
  model: "mdx-kuielab-a-vocals",
  folder: "C:\\Users\\Me\\Music\\Stems\\Midnight Drive",
  stems: ["vocals", "instrumental"],
};

export const BOARDS: Record<string, Board> = {
  "main-idle": { state: IDLE },
  "add-songs": { state: IDLE, addSongs: [] },
  "add-songs-chosen": {
    state: IDLE,
    addSongs: ["C:\\Users\\Me\\Downloads\\Glass Harbor.mp3", "C:\\Users\\Me\\Downloads\\North Window.flac"],
  },
  "main-vr-settings": {
    state: { ...IDLE, split: { ...SPLIT, model: "6_HP-Karaoke-UVR" } },
    tooltip: "About Aggression",
  },
  "main-splitting": {
    state: {
      ...IDLE,
      running: true,
      songs: [
        DONE,
        { id: 2, name: NAMES[1], state: "splitting", progress: 0.62 },
        { id: 3, name: NAMES[2], state: "downloading", progress: 0.3 },
      ],
    },
  },
  "main-empty": { state: { ...IDLE, songs: [] } },
  "main-failed": {
    state: {
      ...IDLE,
      songs: [DONE, { id: 2, name: NAMES[1], state: "failed", reason: "cannot read Paper Boats.mp3" }, READY[2]],
    },
  },
  "main-cpu": { state: { ...IDLE, cpuFallback: "CUDA is not available: no NVIDIA driver" } },
};
