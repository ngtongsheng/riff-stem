// What the mocked backend holds for each board: the songs and values on the design PNGs.

import type { AppState, CacheInfo, GpuInfo, Song, SplitSettings } from "../api.ts";

export interface Board {
  state: AppState;
  /** The accessible name of a tooltip that the picture shows open. */
  tooltip?: string;
  /** Opens "Add songs" with these files dropped on it. */
  addSongs?: string[];
  /** Opens "Choose a model"; `only` cuts the catalog down to these ids. */
  chooseModel?: { only?: readonly string[] };
  /**
   * Opens the player on the first song and moves its sliders: the position in seconds, the volume of each lane.
   * `export` opens its Export popup, `saving` also presses Save, which never ends, and `left` goes back while it
   * saves, which then ends.
   */
  player?: { position?: number; volumes?: readonly number[]; export?: "open" | "saving" | "left" };
  /** The player's stems cannot be read. */
  unreadable?: boolean;
  /** Opens Settings on these facts; `clear` presses "Clear cache" there. */
  settings?: { gpu?: GpuInfo; cache?: CacheInfo; clear?: boolean };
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
  maxMemoryGb: null,
};

const NAMES = ["Midnight Drive", "Paper Boats", "Lantern Hill"];
const READY: Song[] = NAMES.map((name, index) => ({ id: index + 1, name, state: "ready" }));

const IDLE: AppState = {
  songs: READY,
  running: false,
  split: SPLIT,
  lastModel: "fast",
  saveTo: "C:\\Users\\Me\\Music\\Stems",
  export: { kind: "separate", format: "wav" },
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

const PLAYABLE: AppState = { ...IDLE, songs: [{ ...DONE, model: "mel-roformer-vocals" }, READY[1], READY[2]] };

// The export PNGs show M4A picked.
const EXPORTING: AppState = { ...PLAYABLE, export: { kind: "separate", format: "m4a" } };

// The catalog has many more than the PNG shows.
const DRAWN_MODELS = [
  "mel-roformer-vocals",
  "mdx-kuielab-a-vocals",
  "UVR-MDX-NET-Voc_FT",
  "UVR-MDX-NET-Inst_HQ_5",
  "UVR_MDXNET_KARA_2",
  "Reverb_HQ_By_FoxJoy",
  "kuielab_a_drums",
  "kuielab_a_bass",
  "6_HP-Karaoke-UVR",
  "UVR-De-Echo-Normal",
  "UVR-DeNoise-Lite",
  "17_HP-Wind_Inst-UVR",
];

export const GPU: GpuInfo = {
  state: "usable",
  name: "RTX 5060 Ti",
  cuda: "13.5",
  driver: "621.40",
  totalMib: 16 * 1024,
  usedMib: 3 * 1024,
};

const GIB = 1024 ** 3;

export const CACHE: CacheInfo = {
  folder: "C:\\Users\\Me\\AppData\\Local\\Stem",
  nextFolder: null,
  modelsBytes: 0.6 * GIB,
  runtimeBytes: 1.6 * GIB,
  toolsBytes: 0.9 * GIB,
};

/** Its notice is wider than the room beside the title. */
const LONG_FOLDER =
  "D:\\Rehearsal recordings\\Band archive\\Long evening sessions\\Second summer\\Old tapes\\Everything for Stem\\Separation models\\sstem";

const LIMITED: AppState = { ...IDLE, split: { ...SPLIT, maxMemoryGb: 14 } };

export const BOARDS: Record<string, Board> = {
  "main-idle": { state: IDLE },
  "add-songs": { state: IDLE, addSongs: [] },
  "add-songs-chosen": {
    state: IDLE,
    addSongs: ["C:\\Users\\Me\\Downloads\\Glass Harbor.mp3", "C:\\Users\\Me\\Downloads\\North Window.flac"],
  },
  "choose-model": { state: IDLE, chooseModel: { only: DRAWN_MODELS } },
  "choose-model-all": { state: IDLE, chooseModel: {} },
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
  player: { state: PLAYABLE, player: { position: 84, volumes: [80, 100] } },
  export: { state: EXPORTING, player: { position: 84, volumes: [80, 100], export: "open" } },
  "export-saving": { state: EXPORTING, player: { position: 84, volumes: [80, 100], export: "saving" } },
  "main-exported": { state: EXPORTING, player: { position: 84, volumes: [80, 100], export: "left" } },
  "player-unreadable": { state: PLAYABLE, player: {}, unreadable: true },
  "main-empty": { state: { ...IDLE, songs: [] } },
  "main-failed": {
    state: {
      ...IDLE,
      songs: [DONE, { id: 2, name: NAMES[1], state: "failed", reason: "cannot read Paper Boats.mp3" }, READY[2]],
    },
  },
  "main-cpu": { state: { ...IDLE, cpuFallback: "CUDA is not available: no NVIDIA driver" } },
  settings: { state: LIMITED, settings: {} },
  "settings-no-gpu": {
    state: LIMITED,
    settings: { gpu: { state: "unusable", reason: "nvidia-smi not found: no NVIDIA driver installed" } },
  },
  "settings-clear": { state: LIMITED, settings: { clear: true } },
  "settings-changed": { state: LIMITED, settings: { cache: { ...CACHE, nextFolder: LONG_FOLDER } } },
};
