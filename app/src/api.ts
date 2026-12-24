// The Rust side of the window. The state mirrors `src-tauri/src/state.rs`; `preview/state.json` is a real one.

import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Progress is a fraction from 0 to 1, null when the size is unknown. */
export type SongState =
  | { state: "ready" }
  | { state: "downloading"; progress: number | null }
  | { state: "splitting"; progress: number }
  | { state: "done"; model: string; folder: string; stems: string[] }
  | { state: "failed"; reason: string };

export type Song = { id: number; name: string } & SongState;

/** Null means all stems, or the model's own default. */
export interface SplitSettings {
  /** A preset ("best") or a model id. */
  model: string;
  stems: string[] | null;
  noNormalize: boolean;
  sample: boolean;
  overlap: number | null;
  denoise: boolean;
  window: number | null;
  aggression: number | null;
  tta: boolean;
  postProcess: boolean;
  device: "auto" | "cuda" | "coreml" | "cpu";
  precision: "auto" | "fp32" | "fp16";
  /** The most of the card's memory, in whole GB and counting what others hold, that may be in use; null for no limit. */
  maxMemoryGb: number | null;
}

/** The card CUDA runs on, or why there is none to use. Mirrors `src-tauri/src/gpu.rs`. */
export type GpuInfo =
  | { state: "usable"; name: string; cuda: string; driver: string; totalMib: number; usedMib: number }
  | { state: "unusable"; reason: string };

/** Asks the driver each time. */
export const gpuInfo = () => invoke<GpuInfo>("gpu_info");

/** What the cache folder takes on disk. Mirrors `src-tauri/src/cache_folder.rs`. */
export interface CacheInfo {
  /** The folder in use until Stem closes. */
  folder: string;
  /** The folder from the next start on, null when it stays the same. */
  nextFolder: string | null;
  modelsBytes: number;
  runtimeBytes: number;
  toolsBytes: number;
}

export interface ClearedCache {
  bytesFreed: number;
  /** What stayed because it is in use; the runtime can be until Stem closes. */
  kept: ("models" | "runtime" | "tools")[];
}

/** Reads every folder of the cache each time. */
export const cacheInfo = () => invoke<CacheInfo>("cache_info");

/**
 * Keeps the cache in `picked`, in a folder "sstem" there, from the next start on. Resolves to that folder, or to null
 * when it is the one in use. Rejects with a text when it cannot be used. Moves and deletes nothing.
 */
export const setCacheFolder = (picked: string) => invoke<string | null>("set_cache_folder", { picked });

export const openCacheFolder = () => invoke<void>("open_cache_folder");

/** Rejects with a text during a split, a download or an export. Call `listModels` again afterwards. */
export const clearCache = () => invoke<ClearedCache>("clear_cache");

export interface ExportChoice {
  kind: "separate" | "mix";
  format: "wav" | "flac" | "mp3" | "m4a";
}

export interface AppState {
  songs: Song[];
  running: boolean;
  /** For the next run; a running one keeps the settings it started with. */
  split: SplitSettings;
  lastModel: string;
  saveTo: string;
  /** What the Export popup was last saved with. */
  export: ExportChoice;
  /** Why the run uses the CPU although a GPU was asked for. */
  cpuFallback: string | null;
  settingsNotice: string | null;
}

export interface CatalogModel {
  id: string;
  /** `split.model` and `lastModel` hold this instead of the id for the preset models. */
  preset: string | null;
  name: string;
  group: "Presets" | "MDX-Net" | "VR";
  /** Which settings the model has; null for none. */
  method: "mdx-net" | "vr" | null;
  /** What a method setting that is null stands for. */
  defaults: { overlap: number | null; window: number | null; aggression: number | null };
  /** In the order of the buttons and lanes; `name` is what `split.stems` and a done song's `stems` hold. */
  stems: { name: string; label: string }[];
  subLine: string;
  onDisk: boolean;
}

/** Progress is a fraction of the current part (model, runtime, ffmpeg), null when unknown. */
export type ModelDownload = { id: string } & (
  | { state: "downloading"; progress: number | null }
  | { state: "done" }
  | { state: "failed"; reason: string }
);

/** Grouped and in the dialog's order; `preview/catalog.json` is a real one. */
export const listModels = () => invoke<CatalogModel[]>("list_models");

/**
 * Starts a download in the background; asking again while it runs does nothing. Rejects with a text while the cache is
 * being cleared.
 */
export const downloadModel = (id: string) => invoke<void>("download_model", { id });

export const watchDownloads = (onDownload: (download: ModelDownload) => void): Promise<UnlistenFn> =>
  listen<ModelDownload>("model-download", (event) => onDownload(event.payload));

/** Rejects with a text when the model is selected, splitting or downloading. */
export const removeModel = (id: string) => invoke<void>("remove_model", { id });

/** Calls `onState` with the current state and then with every new one. */
export async function watchState(onState: (state: AppState) => void): Promise<UnlistenFn> {
  let changed = false;
  const unlisten = await listen<AppState>("state", (event) => {
    changed = true;
    onState(event.payload);
  });
  const current = await invoke<AppState>("get_state");
  // An event that came in meanwhile is at least as new.
  if (!changed) onState(current);
  return unlisten;
}

/** The FLAC file of one stem of a done song. Rejects with a text when it cannot be read. */
export const readStem = (id: number, stem: string) => invoke<ArrayBuffer>("stem_audio", { id, stem });

/**
 * Saves a done song's stems into `destination`, each on its own or mixed with `gains`, which go by the index of its
 * stems. `onProgress` gets 0 to 1, null while the length is unknown. Rejects with a text when it cannot be saved.
 */
export function exportSong(
  id: number,
  choice: ExportChoice,
  destination: string,
  gains: readonly number[],
  onProgress: (progress: number | null) => void,
) {
  const channel = new Channel<number | null>(onProgress);
  return invoke<void>("export_song", { request: { id, choice, destination, gains }, onProgress: channel });
}

/** Adds files, folders and links; resolves to one line for each that is not a song. */
export const addSongs = (paths: string[], links: string[]) => invoke<string[]>("add_songs", { paths, links });

export const removeSong = (id: number) => invoke<void>("remove_song", { id });

/** Rejects with a text while the cache is being cleared. */
export const split = () => invoke<void>("split");

export const cancelAll = () => invoke<void>("cancel_all");

/** Lets a done or failed song be split again by the next run. */
export const markSongReady = (id: number) => invoke<void>("mark_song_ready", { id });

/** Rejects with a text when the model cannot run with these settings. */
export const setSplitSettings = (settings: SplitSettings) => invoke<void>("set_split_settings", { settings });

/** Rejects with a text when `folder` is not a full path. */
export const setSaveTo = (folder: string) => invoke<void>("set_save_to", { folder });
